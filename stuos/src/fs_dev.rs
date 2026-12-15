use core::{ffi::c_void, iter, mem};

use alloc::vec::Vec;
use spin::Mutex;

const BLOCK_DEVICE_READ_SIZE: u64 = 512;

struct Partition {
    byte_offset: u64,
    byte_length: u64
}

unsafe impl Send for BlockDevice {}
struct BlockDevice {
    driver_private: *mut c_void,
    block_read: BlockRead,
    block_write: BlockWrite,

    //guaranteed to not be empty, since offset 0 length n to represent the whole drive is valid
    partitions: Vec<Partition>
}

static BLOCK_DEVICES: Mutex<Vec<BlockDevice>> = Mutex::new(Vec::new());

pub type BlockRead = unsafe extern "C" fn(
    driver_private: *mut core::ffi::c_void,
    sector_number: u64,
    output: *mut u8,
);

pub type BlockWrite = unsafe extern "C" fn(
    driver_private: *mut core::ffi::c_void,
    sector_number: u64,
    input: *const u8,
);

#[unsafe(no_mangle)]
pub extern "C" fn fs_dev_add_block_device(driver_private: *mut c_void, size_bytes: u64, block_read: BlockRead, block_write: BlockWrite) {
    let mut first_sector = [0u8; 512];
    unsafe { block_read(driver_private, 0, first_sector.as_mut_ptr()) };

    let partitions: Vec<Partition> = iter::once(
        Partition {
            byte_offset: 0,
            byte_length: size_bytes
        })
        .chain(read_mbr(&first_sector))
        .collect();

    BLOCK_DEVICES.lock().push(BlockDevice {
        driver_private,
        block_read,
        block_write,
        partitions,
    });
}

fn read_mbr(first_sector: &[u8; 512]) -> impl Iterator<Item = Partition> {
    #[repr(C, packed)]
    pub struct PartitionEntry {
        pub drive_attributes: u8,
        pub chs_part_start: [u8; 3],
        pub partition_type: u8,
        pub chs_last_sector: [u8; 3],
        pub lba_partition_start: u32,
        pub partition_sector_count: u32,
    }

    #[repr(C, packed)]
    pub struct BootSector {
        pub boot_code: [u8; 440],
        pub disk_id: u32,
        pub reserved: u16,
        pub partition_table: [PartitionEntry; 4],
        pub bootsector_signature: u16,
    }
    assert!(size_of::<BootSector>() == 512);
    let boot_sector: &BootSector = unsafe { mem::transmute(first_sector) };

    let has_right_signature = boot_sector.bootsector_signature == 0xAA55;

    has_right_signature
    .then_some(boot_sector.partition_table.iter())//only loop through the partition table if there is a MBR signature
    .into_iter().flatten()
    .take_while(|partition| partition.partition_sector_count != 0)//a zero sector count signifies end of list
    .map(|partition| Partition {
        byte_offset: partition.lba_partition_start as u64 * BLOCK_DEVICE_READ_SIZE,
        byte_length: partition.partition_sector_count as u64 * BLOCK_DEVICE_READ_SIZE,
    })
}