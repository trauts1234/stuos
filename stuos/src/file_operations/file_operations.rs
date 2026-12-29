use core::{ffi::c_void, fmt::Debug};

use abi::syscalls::off_t;

use crate::{kern_std::path::Path};

pub enum Whence {
    SeekSet,
    SeekCur,
    SeekEnd,
}
impl TryFrom<i32> for Whence {
    type Error = &'static str;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::SeekSet),
            1 => Ok(Self::SeekCur),
            2 => Ok(Self::SeekEnd),
            _ => Err("out of range value for lseek when making an instance of Whence")
        }
    }
}

pub trait FileOperations: Debug {
    /// calling repeatedly will return None until complete, where Some(number of bytes read or 0 for EOF) is returned
    /// will crash on error currently
    fn read_nonblocking(&self, destination: *mut c_void, num_bytes: usize) -> Option<isize>;
    fn write(&self, src: *const c_void, num_bytes: usize) -> usize;
    fn lseek(&self, offset: off_t, whence: Whence) -> off_t;
    fn isatty(&self) -> bool;
    /// If FileOperations represents an open file on the filesystem, return its location (the way the file was originally found, since multiple paths can point to the same thing)
    fn get_path_to_underlying(&self) -> Option<Path>;
    // should automatically close when dropped
}