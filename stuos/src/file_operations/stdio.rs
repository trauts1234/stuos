use core::ffi::c_char;

use crate::{file_operations::file_operations::{FileOperations, Whence}, rs_uapi::syscalls::off_t, tty::{tty_read, tty_write_char}};

pub struct StdoutFileOperations {}

impl FileOperations for StdoutFileOperations {
    fn read_nonblocking(&mut self, destination: *mut core::ffi::c_void, num_bytes: usize) -> Option<isize> {
        panic!("tried to read from stdout")
    }

    fn write(&mut self, src: *const core::ffi::c_void, num_bytes: usize) -> usize {
        let src = src as *const c_char;
        for i in 0..num_bytes {
            unsafe { tty_write_char(src.add(i).read()) };
        }
        num_bytes
    }

    fn lseek(&mut self, offset: off_t, whence: Whence) -> off_t {
        panic!("tried to lseek on stdout")
    }

    fn isatty(&self) -> bool {
        true
    }
}

pub struct StdinFileOperations {}

impl FileOperations for StdinFileOperations {
    fn read_nonblocking(&mut self, destination: *mut core::ffi::c_void, num_bytes: usize) -> Option<isize> {
        let bytes_read = unsafe { tty_read(destination as *mut c_char, num_bytes) };
        if bytes_read == 0 {
            None
        } else {
            Some(bytes_read.try_into().unwrap())
        }
    }

    fn write(&mut self, src: *const core::ffi::c_void, num_bytes: usize) -> usize {
        panic!("tried to write to stdin")
    }

    fn lseek(&mut self, offset: off_t, whence: Whence) -> off_t {
        panic!("tried to lseek on stdin")
    }

    fn isatty(&self) -> bool {
        true
    }
}