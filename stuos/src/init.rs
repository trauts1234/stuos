use core::ptr;

use crate::{elf::instantiate_ELF, fs_fat::mount_fat16, kern_std::path::Path, scheduling::{run_next_task, set_init_process}, vfs::fs4::{OpenOptions, rs_vfs_get}};

#[unsafe(no_mangle)]
pub extern "C" fn remaining_init() -> ! {

    //mount the root drive
    let drive_block_device = rs_vfs_get(&Path::root(), Path::new("/dev/blk1p1").unwrap(), OpenOptions { o_creat: false, o_directory: false, o_trunc: false }).unwrap();
    unsafe { mount_fat16(drive_block_device, c"/".as_ptr()) };

    //start the init process
    let path = Path::new("/bin/stush").unwrap();
    let fuzz = rs_vfs_get(&Path::root(), path, OpenOptions { o_creat: false, o_directory: false, o_trunc: false }).unwrap();
    let argv = [c"stush".as_ptr(), ptr::null()];
    let envp = [c"PATH=/bin".as_ptr(), ptr::null()];
    let elf = unsafe { instantiate_ELF(fuzz, argv.as_ptr(), envp.as_ptr()) };

    set_init_process(elf);
    run_next_task(ptr::null())
}