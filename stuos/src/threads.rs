use core::ffi::c_void;
use crate::{rs_uapi::types::Pid, signals::PerThreadSignals, task_queue::{ChildTaskTemplate, InitTaskTemplate}};

#[repr(C)]
#[derive(Debug, Copy, Clone, Default)]
pub struct ProcessorState {
    // General purpose registers saved by assembly stub
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub r11: u64,
    pub r10: u64,
    pub r9: u64,
    pub r8: u64,
    pub rsi: u64,
    pub rdi: u64,
    pub rbp: u64,
    pub rdx: u64,
    pub rcx: u64,
    pub rbx: u64,
    pub rax: u64,

    // CPU-pushed state from actual interrupt
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
}

impl ProcessorState {
    /// Creates an initial userland processor state to start a sysv ABI function
    pub fn init_for_userland(rip: u64, stack_start: u64, integer_args: [u64; 6]) -> Self {
        Self {
            rdi: integer_args[0],
            rsi: integer_args[1],
            rdx: integer_args[2],
            rcx: integer_args[3],
            r8: integer_args[4],
            r9: integer_args[5],
            rbp: stack_start,
            rsp: stack_start,
            rip,
            cs: 0x1B,
            rflags: 0x202,
            ss: 0x23,
            ..Default::default()
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ChildType {
    WithPgrp(Pid),
    Any,
    PgrpIsMyPgrp,
    WithPid(Pid),
}
impl ChildType {
    //follows the rules from wait() on what to filter based on pid value
    pub fn from_pid(pid: Pid) -> Self {
        match pid {
            -1 => Self::Any,
            0 => Self::PgrpIsMyPgrp,
            x @ 1.. => Self::WithPid(x),
            x @ Pid::MIN..-1 => Self::WithPgrp(x.abs()),
        }
    }
    pub fn is_valid(&self, my_pgrp: Pid, candidate_pid: Pid, candidate_pgrp: Pid) -> bool {
        match *self {
            Self::WithPgrp(x) => x == candidate_pid,
            Self::Any => true,
            Self::PgrpIsMyPgrp => my_pgrp == candidate_pgrp,
            Self::WithPid(x) => x == candidate_pid,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum WaitingState {
    WaitingRead {
        fd_num: usize, //type?
        output_buf: *mut c_void,
        num_bytes: usize,
        output_num_bytes_ptr: *mut usize,
    },
    WaitingChild {
        child_type: ChildType,
        status: *mut i32,
        options: i32, //?
        output_pid: *mut i32,
    },
    WaitingThread {
        thread_id: Pid,
        retval: *mut *mut()
    }
}

pub struct CancelledThread {
    pub return_value: *mut ()
}

#[derive(Debug)]
pub struct Thread {
    pub paused_state: ProcessorState,
    pub waiting_state: Option<WaitingState>,
    pub stack_top: u64,
    pub signals: PerThreadSignals
}

pub struct ThreadTemplate {
    pub rip: u64,
    pub stack_top: u64,
    pub integer_args: [u64; 6]
}

impl InitTaskTemplate<Thread> for ThreadTemplate {

    fn spawn(self) -> Thread {
        Thread {
            paused_state: ProcessorState::init_for_userland(self.rip, self.stack_top, self.integer_args),
            waiting_state: None,
            stack_top: self.stack_top,
            signals: Default::default()
        }
    }
}

impl ChildTaskTemplate<Thread> for ThreadTemplate {
    fn spawn_with_parent(self, _parent: &Thread, _parent_id: Pid) -> Thread {
        self.spawn()
    }
}