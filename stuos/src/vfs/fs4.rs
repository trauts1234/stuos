use core::{ffi::{CStr, c_char, c_int}, mem::MaybeUninit, ptr};
use alloc::ffi::CString;
use thiserror::Error;

use crate::{kern_std::path::{Path, PathErr, ResolutionError}, println, rs_uapi::syscalls::{O_CREAT, O_DIRECTORY, O_NONBLOCK, O_TRUNC, S_IFDIR, S_IFMT, S_IFREG, dirent, mode_t, off_t, stat}, scheduling::queue, vfs::mounting::rs_vfs_resolve_mount};

const DEBUG_VFS: bool = false;

#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct VNodeData {
    #[doc = " Unique ID per file under a mount"]
    pub inode: u64,
    pub mount_id: u64,
}

pub type StatFile = unsafe extern "C" fn(id: VNodeData) -> stat;
pub type ReadDirents = unsafe extern "C" fn(
            inode_num: VNodeData,
            dirent_index: usize,
            dirent_buf: *mut dirent,
            vnode_buf: *mut VNode,
            dirent_count: usize,
        ) -> usize;
pub type WriteFile = unsafe extern "C" fn(
            inode_num: VNodeData,
            offset: off_t,
            input_buf: *const (),
            num_bytes: usize,
        ) -> usize;
pub type ReadFile = unsafe extern "C" fn(
            inode_num: VNodeData,
            offset: off_t,
            output_buf: *mut (),
            num_bytes: usize,
        ) -> isize;
pub type CreateInode = unsafe extern "C" fn(
            parent_inode_num: VNodeData,
            new_inode_type: mode_t,
            name: *const c_char,
        ) -> c_int;
pub type FTruncate = unsafe extern "C" fn(inode_num: VNodeData, len: usize);

#[repr(C)]
#[derive(Debug)]
pub struct VNodeOps {
    pub stat_file: Option<StatFile>,

    pub read_dirents: Option<ReadDirents>,

    pub write_file: Option<WriteFile>,

    pub read_file: Option<ReadFile>,

    pub create_inode: Option<CreateInode>,

    pub ftruncate: Option<FTruncate>,

    pub isatty: bool
}

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct VNode {
    pub id: VNodeData,
    pub operations: &'static VNodeOps
}

impl PartialEq for VNode {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && ptr::eq(self.operations, other.operations)
    }
}
impl Eq for VNode {}

fn directory_lookup(dir: &VNode, name: &str) -> Result<VNode, ()> {
    let mut vnode_buf = MaybeUninit::uninit();
    let mut dirent_buf = dirent { d_ino: 0, d_type: 0, d_name: [0;_] };

    let mut offset = 0usize;
    loop {
        let count = unsafe { (dir.operations.read_dirents.unwrap())(dir.id, offset, &raw mut dirent_buf, vnode_buf.as_mut_ptr(), 1) };
        if count == 0 {
            return Err(());//not found
        }
        assert!(count == 1);
        let item_name = unsafe { CStr::from_ptr(dirent_buf.d_name.as_ptr()) };
        if DEBUG_VFS {println!("in directory lookup searching for {}, found {:?}", name, item_name)};
        if item_name.to_str().unwrap() == name {
            return Ok(unsafe { vnode_buf.assume_init() })
        }
        offset += count;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn vfs_get(cwd_path: *const i8, path: *const i8, open_flags: i32) -> VNode {
    let cwd_path = Path::new(
        unsafe {CStr::from_ptr(cwd_path)}.to_str().unwrap()
    ).unwrap();
    let path = unsafe {CStr::from_ptr(path)}.to_str().unwrap();
    let path = Path::new(path).unwrap();
    if DEBUG_VFS {println!("vfs_get on {:?}", path)};
    rs_vfs_get(&cwd_path, path, open_flags.into()).unwrap()
}

#[unsafe(no_mangle)]
pub extern "C" fn vfs_get_auto_cwd(path: *const i8, open_flags: i32) -> VNode {
    let cwd_path = queue().current().get_cwd().clone();
    let path = unsafe {CStr::from_ptr(path)}.to_str().unwrap();
    let path = Path::new(path).unwrap();
    rs_vfs_get(&cwd_path, path, open_flags.into()).unwrap()
}

#[derive(Error, Debug)]
pub enum VfsGetError {
    #[error(transparent)]
    ResolutionError(#[from] ResolutionError),
    #[error(transparent)]
    PathError(#[from] PathErr),
    #[error("ENOTDIR")]
    ENotDir,
    #[error("ENOENT")]
    ENoEnt,
}

#[derive(Debug)]
pub struct OpenOptions {
    pub o_creat: bool,
    pub o_directory: bool,
    pub o_trunc: bool,
}
impl From<i32> for OpenOptions {
    fn from(value: i32) -> Self {
        assert!(value & !(O_CREAT | O_DIRECTORY | O_TRUNC | O_NONBLOCK) == 0);//must only be flags I recognise
        Self {
            o_creat: (value & O_CREAT) != 0,
            o_directory: (value & O_DIRECTORY) != 0,
            o_trunc: (value & O_TRUNC) != 0,
            //ignore O_NONBLOCK
        }
    }
}
pub fn rs_vfs_get(cwd: &Path, path: Path, open_flags: OpenOptions) -> Result<VNode, VfsGetError> {
    if DEBUG_VFS {println!("searching for {:?} with cwd {:?} - open flags {:?}", path, cwd, open_flags);}
    //resolve .. and .
    let full_path = path.resolve(cwd)?;
    if DEBUG_VFS {println!("resolved {:?}", full_path)}
    //find the mount point and strip its prefix
    let (under_mount_path, mount_root) = rs_vfs_resolve_mount(&full_path).expect("not even / is mounted!");
    if DEBUG_VFS {println!("resolved mounts, now searching for {:?} under {:?}", under_mount_path, mount_root.id);}

    let resolved = match walk_path(mount_root, &under_mount_path) {
        //success
        Ok(vnode) => vnode,
        //something within the path failed
        Err(PathWalkErr::MidPathFailed) => return Err(VfsGetError::ENoEnt),
        Err(PathWalkErr::LastSegmentFailed { parent, last_segment }) => {
            if open_flags.o_creat {
                let mode = if open_flags.o_directory {S_IFDIR} else {S_IFREG};
                //TODO last_segment.as_ptr() doesn't give a pointer to a C string, so stuff breaks. try casting to c string then making pointer
                let last_segment_cstr = CString::new(last_segment).unwrap();
                let return_value = unsafe { (parent.operations.create_inode.unwrap())(parent.id, mode.try_into().unwrap(), last_segment_cstr.as_ptr() as *const i8) };
                assert!(return_value == 0);//TODO error handling
                directory_lookup(&parent, last_segment).unwrap()//ditto
            } else {
                //last part of the file failed
                return Err(VfsGetError::ENoEnt)
            }
        }
    };

    let stat_data = unsafe { (resolved.operations.stat_file.unwrap())(resolved.id) };
    if ((stat_data.st_mode as i32 & S_IFMT) == S_IFDIR) != open_flags.o_directory {
        return Err(VfsGetError::ENotDir)
    }
    if open_flags.o_trunc {
        assert!((stat_data.st_mode as i32 & S_IFMT) == S_IFREG);//tried to open_clear a non-file
        unsafe {(resolved.operations.ftruncate.unwrap())(resolved.id, 0)};
    }

    Ok(resolved)
}
#[derive(Debug, Error)]
enum PathWalkErr<'a> {
    #[error("Segment from within the path failed")]
    MidPathFailed,
    #[error("Last segment {last_segment} failed with parent {parent:?}")]
    LastSegmentFailed {
        parent: VNode,
        last_segment: &'a str
    }
}
fn walk_path(mount_root: VNode, path: &Path) -> Result<VNode, PathWalkErr<'_>> {
    let mut curr = mount_root;
    let mut segments = path.into_iter().peekable();
    while let Some(segment) = segments.next() {
        let is_last = segments.peek().is_none();
        curr = directory_lookup(&curr, segment)
            .map_err(|()| {
                if DEBUG_VFS {println!("failed to find {} with parent {:?}", segment, curr.id)}
                if is_last {
                    PathWalkErr::LastSegmentFailed { parent: curr, last_segment: segment }
                } else {
                    PathWalkErr::MidPathFailed
                }
            })?;
    }
    if DEBUG_VFS {println!("successfully found inode {:?} for path {:?} under mount point {:?}", curr.id, path, mount_root)};
    Ok(curr)
}