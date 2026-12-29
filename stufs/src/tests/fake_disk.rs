use core::iter;

use std::{rc::Rc, sync::Mutex, vec::Vec};

use crate::underlying_device::UnderlyingDevice;

pub struct FakeDisk {
    data: Vec<u8>
}

impl FakeDisk {
    pub fn new(size: usize) -> Self {
        Self {
            data: iter::repeat_n(0, size).collect(),
        }
    }
}

//will crash if used improperly
impl UnderlyingDevice for &Mutex<FakeDisk> {
    type DiskOff = u64;

    fn read_at(&self, destination: &mut [u8], offset: Self::DiskOff) -> bool {
        let Ok(offset) = usize::try_from(offset) else {
            return false;
        };
        let Some(end) = offset.checked_add(destination.len()) else {
            return false;
        };

        let disk = self.lock().unwrap();
        assert!(end <= disk.data.len());

        destination.copy_from_slice(&disk.data[offset..end]);
        true
    }

    fn write_at(&self, src: &[u8], offset: Self::DiskOff) -> bool {
        let Ok(offset) = usize::try_from(offset) else {
            return false;
        };
        let Some(end) = offset.checked_add(src.len()) else {
            return false;
        };

        let mut disk = self.lock().unwrap();
        assert!(end <= disk.data.len());

        disk.data[offset..end].copy_from_slice(src);
        true
    }

    fn disk_size_bytes(&self) -> Self::DiskOff {
        let disk = self.lock().unwrap();
        u64::try_from(disk.data.len()).unwrap()
    }
}