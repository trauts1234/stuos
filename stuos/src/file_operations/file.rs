use core::sync::atomic::{AtomicI64, Ordering};

use crate::{file_operations::file_operations::{FileOperations, Whence}, rs_uapi::syscalls::off_t, vfs::fs4::{ReadFile, VNode, WriteFile}};


#[derive(Debug)]
pub struct OpenFile {
    data: VNode,
    read: ReadFile,
    write: WriteFile,
    offset: AtomicI64
}

impl OpenFile {
    pub fn new(file: VNode, read: ReadFile, write: WriteFile) -> Self {
        Self {
            data: file,
            read,
            write,
            offset: AtomicI64::new(0),
        }
    }
}

impl FileOperations for OpenFile {
    fn read_nonblocking(&self, destination: *mut core::ffi::c_void, num_bytes: usize) -> Option<isize> {
        let bytes_read = unsafe { (self.read)(self.data.id, self.offset.load(Ordering::Relaxed), destination as *mut (), num_bytes) };
        let offset_offset: off_t = bytes_read.try_into().unwrap();
        self.offset.fetch_add(offset_offset, Ordering::Relaxed);
        Some(bytes_read)
    }

    fn write(&self, src: *const core::ffi::c_void, num_bytes: usize) -> usize {
        let bytes_written = unsafe { (self.write)(self.data.id, self.offset.load(Ordering::Relaxed), src as *mut (), num_bytes) };
        bytes_written
    }

    fn lseek(&self, offset: off_t, whence: Whence) -> off_t {
        let file_size = unsafe { (self.data.operations.stat_file.unwrap())(self.data.id).st_size };
        let attempt = match whence {
            Whence::SeekSet => offset,
            Whence::SeekCur => self.offset.load(Ordering::Relaxed) + offset,//TODO TOCTOU here?
            Whence::SeekEnd => file_size + offset,
        };
        assert!(attempt >= 0);
        self.offset.store(attempt, Ordering::Relaxed);
        attempt
    }

    fn isatty(&self) -> bool {
        false
    }
}