use core::ffi::CStr;

use alloc::vec::Vec;
use spin::Mutex;

use crate::{fs2::VNode, kern_std::path::Path, println};

const DEBUG_MOUNTING: bool = false;

static MOUNTS: Mutex<Vec<(Path, VNode)>> = Mutex::new(Vec::new());

#[unsafe(no_mangle)]
pub extern "C" fn vfs_add_mount(mount_against: *const i8, filesystem_root: VNode) {
    let mount_against = unsafe {CStr::from_ptr(mount_against)}.to_str().unwrap();
    let mount_against = Path::new(mount_against).unwrap();
    rs_vfs_add_mount(mount_against, filesystem_root);
}

pub fn rs_vfs_add_mount(mount_against: Path, filesystem_root: VNode) {
    assert!(mount_against.absolute());
    assert!(mount_against.resolved());
    if DEBUG_MOUNTING {println!("mounting {:?}", mount_against)};
    MOUNTS.try_lock().unwrap()
    .push((mount_against, filesystem_root));
}

/// ### Returns
/// (path from the mount point to the file, mount point root)
/// 
/// i.e if you search for /home/stu/foo/bar.txt, with /home/stu mounted, you would get (foo/bar.txt, vnode for /home/stu)
pub fn rs_vfs_resolve_mount(path: &Path) -> Option<(Path, VNode)> {
    if DEBUG_MOUNTING {
        println!("finding mounts for {}", path.to_canonical())
    }
    MOUNTS.try_lock().unwrap()
    .iter()
    .filter_map(|(p, v)| path.remove_prefix(p).ok().map(|rel| (rel, v)))//get only parent paths e.g get c/d for /a/b/c/d with mount /a/b
    .max_by_key(|(p, _)| p.into_iter().count())//get the longest parent, since that is the mount point
    .inspect(|(p,_)| if DEBUG_MOUNTING {println!("from best mount point, follow {:?}", p)})
    .map(|(p,v)| (p.clone(),v.clone()))
}