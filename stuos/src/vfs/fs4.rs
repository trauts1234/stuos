use core::{ffi::{CStr, c_char, c_int}, mem::MaybeUninit, ptr};
use alloc::{boxed::Box, ffi::CString};
use thiserror::Error;

use crate::{file_operations::file_operations::{FileOperations, Whence}, kern_std::path::{Path, PathErr, ResolutionError}, println, rs_uapi::syscalls::{O_CREAT, O_DIRECTORY, O_NONBLOCK, O_RDWR, O_TRUNC, S_IFDIR, S_IFMT, S_IFREG, dirent, mode_t, off_t, stat}, vfs::mounting::rs_vfs_resolve_mount};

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
pub type VNodeOpen = fn(file: File) -> Box<dyn FileOperations>;

#[repr(C)]
#[derive(Debug)]
pub struct VNodeOps {
    pub stat_file: Option<StatFile>,
    pub read_dirents: Option<ReadDirents>,
    pub create_inode: Option<CreateInode>,
    pub ftruncate: Option<FTruncate>,
    pub open: Option<VNodeOpen>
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

/// VNode plus metadata
#[derive(Debug, Clone)]
pub struct File {
    pub vnode: VNode,
    /// resolved and absolute
    /// two different paths (and hence instances of File) could point to the same vnode
    pub path: Path
}

fn directory_lookup(dir: &File, name: &str) -> Result<File, ()> {
    let mut vnode_buf = MaybeUninit::uninit();
    let mut dirent_buf = dirent { d_ino: 0, d_type: 0, d_name: [0;_] };

    let mut offset = 0usize;
    loop {
        let count = unsafe { (dir.vnode.operations.read_dirents.unwrap())(dir.vnode.id, offset, &raw mut dirent_buf, vnode_buf.as_mut_ptr(), 1) };
        if count == 0 {
            return Err(());//not found
        }
        assert!(count == 1);
        let item_name = unsafe { CStr::from_ptr(dirent_buf.d_name.as_ptr()) };
        if DEBUG_VFS {println!("in directory lookup searching for {}, found {:?}", name, item_name)};
        if item_name.to_str().unwrap() == name {
            return Ok(File {
                vnode: unsafe { vnode_buf.assume_init() },
                path: dir.path.clone().add_segment(name).unwrap()
            })
        }
        offset += count;
    }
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
        assert!(value & !(O_CREAT | O_DIRECTORY | O_TRUNC | O_NONBLOCK | O_RDWR) == 0);//must only be flags I recognise
        // assert!(value & O_RDONLY != 0 && value & O_WRONLY != 0);//must be read and write
        Self {
            o_creat: (value & O_CREAT) != 0,
            o_directory: (value & O_DIRECTORY) != 0,
            o_trunc: (value & O_TRUNC) != 0,
            //ignore O_NONBLOCK
        }
    }
}
pub fn vfs_get(cwd: &Path, path: Path, open_flags: OpenOptions) -> Result<File, VfsGetError> {
    if DEBUG_VFS {println!("searching for {:?} with cwd {:?} - open flags {:?}", path, cwd, open_flags);}
    //resolve .. and .
    let full_path = path.resolve(cwd)?;
    if DEBUG_VFS {println!("resolved {:?}", full_path)}
    //find the mount point and strip its prefix
    let (under_mount_path, mount_root) = rs_vfs_resolve_mount(&full_path).expect("not even / is mounted!");
    if DEBUG_VFS {println!("resolved mounts, now searching for {:?} under {:?}", under_mount_path, mount_root);}

    let resolved = match walk_path(mount_root, &under_mount_path) {
        //success
        Ok(vnode) => vnode,
        //something within the path failed
        Err(PathWalkErr::MidPathFailed) => return Err(VfsGetError::ENoEnt),
        Err(PathWalkErr::LastSegmentFailed { parent, last_segment }) => {
            if open_flags.o_creat {
                let mode = if open_flags.o_directory {S_IFDIR} else {S_IFREG};
                // last_segment.as_ptr() doesn't give a pointer to a C string, so stuff breaks. try casting to c string then making pointer
                let last_segment_cstr = CString::new(last_segment).unwrap();
                let return_value = unsafe { (parent.vnode.operations.create_inode.unwrap())(parent.vnode.id, mode.try_into().unwrap(), last_segment_cstr.as_ptr() as *const i8) };
                assert!(return_value == 0);//TODO error handling
                directory_lookup(&parent, last_segment).unwrap()//ditto
            } else {
                //last part of the file failed
                return Err(VfsGetError::ENoEnt)
            }
        }
    };

    let stat_data = unsafe { (resolved.vnode.operations.stat_file.unwrap())(resolved.vnode.id) };
    if ((stat_data.st_mode as i32 & S_IFMT) == S_IFDIR) != open_flags.o_directory {
        return Err(VfsGetError::ENotDir)
    }
    if open_flags.o_trunc {
        assert!((stat_data.st_mode as i32 & S_IFMT) == S_IFREG);//tried to open_clear a non-file
        unsafe {(resolved.vnode.operations.ftruncate.unwrap())(resolved.vnode.id, 0)};
    }

    Ok(resolved)
}
#[derive(Debug, Error)]
enum PathWalkErr<'a> {
    #[error("Segment from within the path failed")]
    MidPathFailed,
    #[error("Last segment {last_segment} failed with parent {parent:?}")]
    LastSegmentFailed {
        parent: File,
        last_segment: &'a str
    }
}
fn walk_path(mount_root: File, path: &Path) -> Result<File, PathWalkErr<'_>> {
    let mut curr = mount_root;
    let mut segments = path.into_iter().peekable();
    while let Some(segment) = segments.next() {
        let is_last = segments.peek().is_none();
        curr = directory_lookup(&curr, segment)
            .map_err(|()| {
                if DEBUG_VFS {println!("failed to find {} with parent {:?}", segment, curr.vnode.id)}
                if is_last {
                    PathWalkErr::LastSegmentFailed { parent: curr, last_segment: segment }
                } else {
                    PathWalkErr::MidPathFailed
                }
            })?;
    }
    if DEBUG_VFS {println!("successfully found inode {:?} for path {:?}", curr.vnode.id, path)};
    Ok(curr)
}

#[unsafe(no_mangle)]
extern "C" fn c_read_file(vnode: &File, offset: off_t, output_buf: *mut (), num_bytes: usize) -> isize {
    let open = vnode.vnode.operations.open.unwrap()(vnode.clone());
    open.lseek(offset, Whence::SeekSet);
    loop {
        if let Some(x) = open.read_nonblocking(output_buf.cast(), num_bytes) {
            break x;
        }
    }
}

#[unsafe(no_mangle)]
extern "C" fn c_write_file(vnode: &File, offset: off_t, input_buf: *const (), num_bytes: usize) -> usize {
    let open = vnode.vnode.operations.open.unwrap()(vnode.clone());
    open.lseek(offset, Whence::SeekSet);
    open.write(input_buf.cast(), num_bytes)
}