use alloc::vec::Vec;
use spin::Mutex;

use crate::{kern_std::path::Path, println, vfs::fs4::{File, VNode}};

const DEBUG_MOUNTING: bool = false;

static MOUNTS: Mutex<Vec<File>> = Mutex::new(Vec::new());

pub fn rs_vfs_add_mount(mount_against: Path, filesystem_root: VNode) {
    assert!(mount_against.absolute());
    assert!(mount_against.resolved());
    let file = File {
        vnode: filesystem_root,
        path: mount_against,
    };
    if DEBUG_MOUNTING {println!("mounting {:?}", file)};
    MOUNTS.try_lock().unwrap()
    .push(file);
}

/// ### Returns
/// (path from the mount point to the file, mount point root)
/// 
/// i.e if you search for /home/stu/foo/bar.txt, with /home/stu mounted, you would get (foo/bar.txt, vnode for /home/stu)
pub fn rs_vfs_resolve_mount(path: &Path) -> Option<(Path, File)> {
    if DEBUG_MOUNTING {
        println!("finding mounts for {}", path)
    }
    MOUNTS.try_lock().unwrap()
    .iter()
    .filter_map(|f| path.remove_prefix(&f.path).ok().map(|rel| (rel, f)))//get only parent paths e.g get c/d for /a/b/c/d with mount /a/b
    .inspect(|(_, f)| if DEBUG_MOUNTING {println!("candidate mount point {:?}", f)})
    .min_by_key(|(p, _)| p.into_iter().count())//get the mount point that provides the shortest remaining path since that is the longest parent
    .inspect(|(p,_)| if DEBUG_MOUNTING {println!("from best mount point, follow {:?}", p)})
    .map(|(p,v)| (p.clone(),v.clone()))
}