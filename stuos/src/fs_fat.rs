use core::ffi::{c_char, c_int};
use crate::{kern_std::path::Path, rs_uapi::syscalls::{dirent, mode_t, off_t, stat}, vfs::{fs4::{VNode, VNodeData, VNodeOps}, mounting::rs_vfs_add_mount}};

unsafe extern "C" {
    fn add_fat16_mount(block_device: VNode) -> VNodeData;
    fn fat_stat_file(inode_num: VNodeData) -> stat;
    fn fat_read_file(
        inode_num: VNodeData,
        offset: off_t,
        output_buf: *mut (),
        num_bytes: usize,
    ) -> isize;
    fn fat_write_file(
        inode_num: VNodeData,
        offset: off_t,
        input_buf: *const (),
        num_bytes: usize,
    ) -> usize;
    fn fat_create_inode(
        parent_inode_num: VNodeData,
        new_inode_type: mode_t,
        name: *const c_char,
    ) -> c_int;
    fn fat_ftruncate(inode_num: VNodeData, len: usize);

    fn fat_read_dirents(
        inode_num: VNodeData,
        dirent_index: usize,
        dirent_buf: *mut dirent,
        vnode_buf: *mut VNode,
        dirent_count: usize,
    ) -> usize;
}

const FAT_OPERATIONS: VNodeOps = VNodeOps {
    stat_file: Some(fat_stat_file),
    read_dirents: Some(fat_read_dirents),
    write_file: Some(fat_write_file),
    read_file: Some(fat_read_file),
    create_inode: Some(fat_create_inode),
    ftruncate: Some(fat_ftruncate),
    isatty: false,
};

#[unsafe(no_mangle)]
///for internal use in the FAT filesystem only
pub fn fat_make_vnode(id: VNodeData) -> VNode {
    VNode {
        id: id,
        operations: &FAT_OPERATIONS,
    }
}

pub fn mount_fat16(block_device: VNode, mount_location: Path) {
    let vnode_id = unsafe { add_fat16_mount(block_device) };
    let vnode = fat_make_vnode(vnode_id);
    rs_vfs_add_mount(mount_location, vnode);
}