use core::ptr;

use stufs::underlying_device::{StuDiskOff, UnderlyingDevice};

use crate::file_operations::{file::OpenFile, file_operations::{FileOperations, Whence}};

impl UnderlyingDevice for OpenFile {
    fn read_at(&self, destination: &mut [u8], offset: StuDiskOff) -> bool {
        //cast the types, or return an error
        let Ok(offset) = offset.try_into() else {return false};

        self.lseek(offset, Whence::SeekSet);
        loop {
            if let Some(_) = self.read_nonblocking(destination.as_mut_ptr().cast(), destination.len()) {
                return true;
            }
        }
    }

    fn write_at(&self, src: &[u8], offset: StuDiskOff) -> bool {
        let Ok(offset) = offset.try_into() else {return false};

        self.lseek(offset, Whence::SeekSet);
        self.write(src.as_ptr().cast(), src.len());
        true
    }

    fn disk_size_bytes(&self) -> StuDiskOff {
        let current_offset = self.lseek(0, Whence::SeekCur);
        let disk_size = self.lseek(0, Whence::SeekEnd);
        self.lseek(current_offset, Whence::SeekSet);
        disk_size.try_into().unwrap_or(0)
    }
}