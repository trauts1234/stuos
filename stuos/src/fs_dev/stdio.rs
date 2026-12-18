use crate::{rs_uapi::syscalls::off_t, vfs::fs4::{VNodeData, VNodeOps}};

pub const TTY_OPERATIONS: VNodeOps = VNodeOps {
    stat_file: None,
    read_dirents: None,
    write_file: Some(stdout_write),
    read_file: Some(stdin_read),
    create_inode: None,
    ftruncate: None,
    isatty: true,
};

pub unsafe extern "C" fn stdout_write(inode_num: VNodeData, offset: off_t, input_buf: *const (), num_bytes: usize) -> usize {
    todo!()
}

//TODO this may have to be nonblocking
//TODO nonblocking file IO?????
pub unsafe extern "C" fn stdin_read(inode_num: VNodeData, offset: off_t, output_buf: *mut (), num_bytes: usize) -> isize {
    todo!()
}