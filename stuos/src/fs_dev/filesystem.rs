use core::{ffi::c_void, iter, str::FromStr, sync::atomic::AtomicU64};

use alloc::{ffi::CString, format, string::String, vec::Vec};
use spin::Mutex;

use crate::{fs_dev::{block_devices::{BLOCK_OPERATIONS, BlockRead, BlockWrite, Partition, read_mbr}, stdio::TTY_OPERATIONS}, kern_std::path::Path, rs_uapi::syscalls::{DT_BLK, dirent}, vfs::{fs4::{VNode, VNodeData, VNodeOps}, mounting::rs_vfs_add_mount}};

const DEV_ROOT_DIR_INODE: u64 = u64::MAX;

static NEXT_BLOCKDEV_NUM: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub(crate) enum Device {
    BlockPartition(Partition),
    TTYAlias
}

pub(crate) static DEVICES: Mutex<Vec<Device>> = Mutex::new(Vec::new());

const DEV_ROOT_OPERATIONS: VNodeOps = VNodeOps {
    stat_file: None,
    read_dirents: Some(root_read_dirents),
    write_file: None,
    read_file: None,
    create_inode: None,
    ftruncate: None,
    isatty: false,
};


#[unsafe(no_mangle)]
pub extern "C" fn fs_dev_add_block_device(driver_private: *mut c_void, size_bytes: u64, block_read: BlockRead, block_write: BlockWrite) {
    let mut first_sector = [0u8; 512];
    unsafe { block_read(driver_private, 0, first_sector.as_mut_ptr()) };

    let block_dev_num = NEXT_BLOCKDEV_NUM.fetch_add(1, core::sync::atomic::Ordering::Relaxed);

    let partitions = iter::once((0, size_bytes))
        .chain(read_mbr(&first_sector))
        .enumerate()
        .map(|(i, (byte_offset, byte_length))| Device::BlockPartition(Partition {
            driver_private,
            block_read,
            block_write,
            block_dev_num,
            byte_offset,
            byte_length,
            partition_num: i as u64,
        }));

    DEVICES.lock().extend(
        partitions
    );
}

#[unsafe(no_mangle)]
pub extern "C" fn devfs_init() {
    //push the default tty
    // DEVICES.lock().push(Device::TTYAlias);

    rs_vfs_add_mount(
        Path::new("/dev").unwrap(),
        VNode {
            id: VNodeData {
                inode: DEV_ROOT_DIR_INODE,
                mount_id: 0,
            },
            operations: &DEV_ROOT_OPERATIONS,
        }
    );
}

fn string_to_char_array(data: &str) -> [i8; 256] {
    let c_string = CString::from_str(data).unwrap();
    let bytes = c_string.as_bytes_with_nul();
    assert!(bytes.len() <= 256);

    let mut buf = [0; 256];
    for (i, &b) in bytes.iter().take(256).enumerate() {
        buf[i] = b as i8;
    }
    buf
}

extern "C" fn root_read_dirents(id: VNodeData, dirent_idx: usize, dirent_buf: *mut dirent, vnode_buf: *mut VNode, count: usize) -> usize {
    assert!(id.mount_id == 0);
    assert!(id.inode == DEV_ROOT_DIR_INODE);

    let devices = DEVICES.lock();

    let mut current_count = 0;
    //loop through count items, from the dirent_idx'th one
    for (dev_idx,dev) in devices.iter().enumerate().skip(dirent_idx).take(count) {
        match dev {
            Device::BlockPartition(Partition { driver_private, block_read, block_write, block_dev_num, byte_offset, byte_length, partition_num }) => {
                let partition_name = if *partition_num == 0 {String::new()} else {format!("p{}", partition_num)};
                let name = format!("blk{}{}", block_dev_num, partition_name);

                unsafe {
                    dirent_buf.add(current_count).write(dirent {
                        d_ino: dev_idx as u64,
                        d_type: DT_BLK as u8,
                        d_name: string_to_char_array(&name),
                    });
                    vnode_buf.add(current_count).write(VNode {
                        id: VNodeData { inode: dev_idx as u64, mount_id: 0 },
                        operations: &BLOCK_OPERATIONS,
                    })
                };
                current_count += 1;
            }
            Device::TTYAlias => {
                let inode_num = dev_idx << 16;
                if current_count >= count {return current_count}
                unsafe {
                    dirent_buf.add(current_count).write(dirent {
                        d_ino: inode_num as u64,
                        d_type: 0,//TODO
                        d_name: string_to_char_array("tty"),
                    });
                    vnode_buf.add(current_count).write(VNode {
                        id: VNodeData { inode: inode_num as u64, mount_id: 0 },
                        operations: &TTY_OPERATIONS,
                        
                    })
                };
                current_count += 1;
            },
        }
    }

    current_count
}