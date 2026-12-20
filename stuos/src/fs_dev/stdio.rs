use alloc::boxed::Box;

use crate::{file_operations::{file_operations::FileOperations, stdio::Stdio}, rs_uapi::syscalls::{S_IFCHR, stat}, vfs::fs4::{VNode, VNodeData, VNodeOps}};

pub const TTY_OPERATIONS: VNodeOps = VNodeOps {
    stat_file: Some(tty_stat),
    read_dirents: None,
    create_inode: None,
    ftruncate: None,
    open: Some(tty_open)
};

fn tty_open(_id: VNode) -> Box<dyn FileOperations> {
    Box::new(Stdio{})
}

unsafe extern "C" fn tty_stat(id: VNodeData) -> stat {
    stat {
        st_ino: id.inode,
        st_mode: S_IFCHR as u32,
        st_uid: 0,
        st_gid: 0,
        st_size: 0,
    }
}