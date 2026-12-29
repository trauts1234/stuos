use core::{cmp::min, fmt::Debug};

use alloc::{collections::VecDeque, sync::Arc};
use spin::mutex::Mutex;

use crate::file_operations::file_operations::FileOperations;


struct PipeData {
    data: VecDeque<u8>,
    reader_alive: bool,
    writer_alive: bool
}


pub struct PipeReadEnd(Arc<Mutex<PipeData>>);

pub struct PipeWriteEnd(Arc<Mutex<PipeData>>);

pub fn make_pipe() -> (PipeReadEnd, PipeWriteEnd) {
    let data = Arc::new(Mutex::new(PipeData {
        data: VecDeque::new(),
        reader_alive: true,
        writer_alive: true,
    }));

    (
        PipeReadEnd(data.clone()),
        PipeWriteEnd(data)
    )
}

impl Debug for PipeReadEnd {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PipeReadEnd").finish_non_exhaustive()
    }
}
impl Debug for PipeWriteEnd {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PipeWriteEnd").finish_non_exhaustive()
    }
}

impl FileOperations for PipeReadEnd {
    fn read_nonblocking(&self, destination: *mut core::ffi::c_void, num_bytes: usize) -> Option<isize> {
        let mut pipe_data = self.0.try_lock().unwrap();

        if !pipe_data.writer_alive {
            return Some(0);//EOF sentinel as there are no writers
        }

        if pipe_data.data.is_empty() {
            return None;
        }

        //copy as many bytes as possible
        let destination = destination as *mut u8;
        let amount_to_drain = min(num_bytes, pipe_data.data.len());
        let num_read = pipe_data.data.drain(..amount_to_drain)
            .enumerate()
            .inspect(|&(i,x)| unsafe { *destination.add(i) = x })
            .count();

        Some(num_read.try_into().unwrap())
    }

    fn write(&self, src: *const core::ffi::c_void, num_bytes: usize) -> usize {
        panic!("tried to write into the read end of a pipe")
    }

    fn lseek(&self, offset: crate::rs_uapi::syscalls::off_t, whence: super::file_operations::Whence) -> crate::rs_uapi::syscalls::off_t {
        panic!("tried to lseek on a pipe")
    }

    fn isatty(&self) -> bool {
        false
    }
    
    fn get_path_to_underlying(&self) -> Option<crate::kern_std::path::Path> {
        None
    }
}

impl Drop for PipeReadEnd {
    fn drop(&mut self) {
        self.0.try_lock().unwrap().reader_alive = false;
    }
}

impl FileOperations for PipeWriteEnd {
    fn read_nonblocking(&self, destination: *mut core::ffi::c_void, num_bytes: usize) -> Option<isize> {
        panic!("tried to read from the write end of a pipe")
    }

    fn write(&self, src: *const core::ffi::c_void, num_bytes: usize) -> usize {
        let mut pipe_data = self.0.try_lock().unwrap();

        if !pipe_data.reader_alive {
            todo!("send signal SIGPIPE (or return EPIPE if the signal is ignored)")
        }

        let src = src as *const u8;
        for i in 0..num_bytes {
            pipe_data.data.push_back(unsafe { src.add(i).read() });
        }

        num_bytes
    }

    fn lseek(&self, offset: crate::rs_uapi::syscalls::off_t, whence: super::file_operations::Whence) -> crate::rs_uapi::syscalls::off_t {
        panic!("tried to lseek on a pipe")
    }

    fn isatty(&self) -> bool {
        false
    }
    
    fn get_path_to_underlying(&self) -> Option<crate::kern_std::path::Path> {
        None
    }
}

impl Drop for PipeWriteEnd {
    fn drop(&mut self) {
        self.0.try_lock().unwrap().writer_alive = false;
    }
}