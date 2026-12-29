#![no_std]

extern crate alloc;

mod scheduling;
pub mod rs_uapi;
pub mod processes;
mod syscall_handlers;
#[allow(dead_code, nonstandard_style)]
pub mod memory;
pub mod apic;
pub mod kern_std;
pub mod vfs;
mod file_operations;
mod tty;
pub mod task_queue;
mod virtual_range_tracker;
mod physical_slab_allocation;
mod limine_settings;
mod limine;
mod fs_dev;
mod elf;
mod init;
mod fs_fat;
mod signals;
mod threads;
mod fs_stu;