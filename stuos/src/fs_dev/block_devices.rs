use core::{ffi::c_void, mem};

use alloc::{boxed::Box, vec::Vec};

use crate::{file_operations::{file::OpenFile, file_operations::FileOperations}, fs_dev::filesystem::{DEVICES, Device}, rs_uapi::syscalls::{S_IFBLK, off_t, stat}, vfs::fs4::{VNode, VNodeData, VNodeOps}};

const BLOCK_DEVICE_READ_SIZE: u64 = 512;

pub const BLOCK_OPERATIONS: VNodeOps = VNodeOps {
    stat_file: Some(blockdev_stat),
    read_dirents: None,
    create_inode: None,
    ftruncate: None,
    open: Some(blockdev_open),
};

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

unsafe impl Send for Partition {}
#[derive(Debug)]
pub struct Partition {
    //shared between all of the same block device
    pub driver_private: *mut c_void,
    pub block_read: BlockRead,
    pub block_write: BlockWrite,
    pub block_dev_num: u64,

    pub byte_offset: u64,
    pub byte_length: u64,
    pub partition_num: u64,
}

fn blockdev_open(id: VNode) -> Box<dyn FileOperations> {
    Box::new(OpenFile::new(id, blockdev_read_file, blockdev_write_file))
}

pub(crate) extern "C" fn blockdev_stat(id: VNodeData) -> stat {
    assert!(id.mount_id == 0);
    let devs = DEVICES.lock();
    let part = get_block_device(&devs, id.inode);

    stat {
        st_ino: id.inode,
        st_mode: S_IFBLK as u32,
        st_uid: 0,
        st_gid: 0,
        st_size: part.byte_length as i64
    }
}

pub(crate) extern "C" fn blockdev_write_file(
    id: VNodeData,
    offset: off_t,
    input_buf: *const (),
    num_bytes: usize,
) -> usize {
    assert!(id.mount_id == 0);
    if num_bytes == 0 {
        return 0;
    }

    let devs = DEVICES.lock();
    let part = get_block_device(&devs, id.inode);

    //make offset into the partition relative to the whole disk
    let offset = offset.strict_add_unsigned(part.byte_offset);
    let offset = u64::try_from(offset).expect("block device write offset must be nonnegative");
    let mut sector_number = offset / BLOCK_DEVICE_READ_SIZE;
    let mut offset_in_sector = (offset % BLOCK_DEVICE_READ_SIZE) as usize;
    let mut bytes_written = 0;

    while bytes_written < num_bytes {
        let mut data = [0u8; BLOCK_DEVICE_READ_SIZE as usize];
        unsafe {
            (part.block_read)(part.driver_private, sector_number, data.as_mut_ptr());
        }

        let bytes_to_write = core::cmp::min(
            BLOCK_DEVICE_READ_SIZE as usize - offset_in_sector,
            num_bytes - bytes_written,
        );
        unsafe {
            core::ptr::copy_nonoverlapping(
                input_buf.cast::<u8>().add(bytes_written),
                data.as_mut_ptr().add(offset_in_sector),
                bytes_to_write,
            );
            (part.block_write)(part.driver_private, sector_number, data.as_ptr());
        }

        bytes_written += bytes_to_write;
        sector_number += 1;
        offset_in_sector = 0;
    }

    num_bytes
}

pub(crate) extern "C" fn blockdev_read_file(
    id: VNodeData,
    offset: off_t,
    output_buf: *mut (),
    num_bytes: usize,
) -> isize {
    assert!(id.mount_id == 0);
    if num_bytes == 0 {
        return 0;
    }

    let devs = DEVICES.lock();
    let part = get_block_device(&devs, id.inode);

    //make offset into the partition relative to the whole disk
    let offset = offset.strict_add_unsigned(part.byte_offset);
    let offset = u64::try_from(offset).expect("block device read offset must be nonnegative");
    let mut sector_number = offset / BLOCK_DEVICE_READ_SIZE;
    let mut offset_in_sector = (offset % BLOCK_DEVICE_READ_SIZE) as usize;
    let mut bytes_read = 0;

    while bytes_read < num_bytes {
        let mut data = [0u8; BLOCK_DEVICE_READ_SIZE as usize];
        unsafe {
            (part.block_read)(part.driver_private, sector_number, data.as_mut_ptr());
        }

        let bytes_to_read = core::cmp::min(
            BLOCK_DEVICE_READ_SIZE as usize - offset_in_sector,
            num_bytes - bytes_read,
        );
        unsafe {
            core::ptr::copy_nonoverlapping(
                data.as_ptr().add(offset_in_sector),
                output_buf.cast::<u8>().add(bytes_read),
                bytes_to_read,
            );
        }

        bytes_read += bytes_to_read;
        sector_number += 1;
        offset_in_sector = 0;
    }

    isize::try_from(bytes_read).expect("block device read length exceeds isize")
}

fn get_block_device<'a>(devices: &'a spin::MutexGuard<'a, Vec<Device>>, inode: u64) -> &'a Partition {
    let blk = &devices[inode as usize];
    match blk {
        Device::BlockPartition(p) => p,
        Device::TTYAlias => unreachable!(),
    }
}

//returns iterator of (offset,length)
pub fn read_mbr(first_sector: &[u8; 512]) -> impl Iterator<Item = (u64, u64)> {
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
    .map(|partition| (
        partition.lba_partition_start as u64 * BLOCK_DEVICE_READ_SIZE,
        partition.partition_sector_count as u64 * BLOCK_DEVICE_READ_SIZE
    ))
}