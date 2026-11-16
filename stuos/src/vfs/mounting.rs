use core::ffi::CStr;

use alloc::vec::Vec;
use spin::Mutex;

use crate::{fs2::VNode, kern_std::path_resolution::ResolvedPath, println};

const DEBUG_MOUNTING: bool = true;

static MOUNTS: Mutex<Vec<(ResolvedPath, VNode)>> = Mutex::new(Vec::new());

#[unsafe(no_mangle)]
pub extern "C" fn vfs_add_mount(mount_against: *const i8, filesystem_root: VNode) {
    let mount_against = unsafe {CStr::from_ptr(mount_against)}.to_str().unwrap();
    let mount_against = ResolvedPath::make_cwd(mount_against).unwrap();
    rs_vfs_add_mount(mount_against, filesystem_root);
}

pub fn rs_vfs_add_mount(mount_against: ResolvedPath, filesystem_root: VNode) {
    MOUNTS.try_lock().unwrap()
    .push((mount_against, filesystem_root));
}

pub fn rs_vfs_resolve_mount(path: &ResolvedPath) -> Option<(ResolvedPath, VNode)> {
    if DEBUG_MOUNTING {
        println!("finding mounts for {}", path)
    }
    MOUNTS.try_lock().unwrap()
    .iter()
    .filter(|(p,_)| path.is_subpath_of(p))//get only parent paths e.g get /a/b for /a/b/c/d
    .inspect(|(p,_)| if DEBUG_MOUNTING {println!("candidate mount point {}", p)})
    .max_by_key(|(p, _)| p.into_iter().count())//get the longest parent, since that is the mount point
    .inspect(|(p,_)| if DEBUG_MOUNTING {println!("best mount point {}", p)})
    .map(|(p,v)| (p.clone(),v.clone()))
}