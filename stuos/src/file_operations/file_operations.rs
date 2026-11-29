use core::ffi::c_void;

use crate::rs_uapi::syscalls::off_t;

pub enum Whence {
    SeekSet,
    SeekCur,
    SeekEnd,
}

pub trait FileOperations {
    // calling repeatedly will return None until complete, where Some(number of bytes read or 0 for EOF) is returned
    // will crash on error currently
    fn read_nonblocking(&mut self, destination: *mut c_void, num_bytes: usize) -> Option<isize>;
    fn write(&mut self, src: *const c_void, num_bytes: usize) -> usize;
    fn lseek(&mut self, offset: off_t, whence: Whence) -> off_t;
    fn isatty(&self) -> bool;
    // should automatically close when dropped
}