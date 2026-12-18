use core::ffi::c_char;
use crate::vfs::fs4::VNode;

unsafe extern "C" {
    pub fn mount_fat16(block_device: VNode, mount_name: *const c_char);
}