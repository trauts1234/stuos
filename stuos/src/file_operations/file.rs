use crate::{file_operations::file_operations::{FileOperations, Whence}, fs2::VNode, rs_uapi::syscalls::off_t};


pub struct OpenFile {
    data: VNode,
    offset: off_t
}

impl OpenFile {
    pub fn new(file: VNode) -> Self {
        Self { data: file, offset: 0 }
    }
}

impl FileOperations for OpenFile {
    fn read_nonblocking(&mut self, destination: *mut core::ffi::c_void, num_bytes: usize) -> Option<isize> {
        let bytes_read = unsafe { self.data.read_file.unwrap()(self.data.id, self.offset, destination as *mut (), num_bytes) };
        let offset_offset: off_t = bytes_read.try_into().unwrap();
        self.offset += offset_offset;
        Some(bytes_read)
    }

    fn write(&mut self, src: *const core::ffi::c_void, num_bytes: usize) -> usize {
        let bytes_written = unsafe { self.data.write_file.unwrap()(self.data.id, self.offset, src as *mut (), num_bytes) };
        bytes_written
    }

    fn lseek(&mut self, offset: off_t, whence: Whence) -> off_t {
        let file_size = unsafe { self.data.stat_file.unwrap()(self.data.id).st_size };
        let attempt = match whence {
            Whence::SeekSet => offset,
            Whence::SeekCur => self.offset + offset,
            Whence::SeekEnd => file_size + offset,
        };
        assert!(attempt >= 0 && attempt < file_size);
        self.offset = attempt;
        attempt
    }

    fn isatty(&self) -> bool {
        false
    }
}