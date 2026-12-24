use core::ffi::c_void;
use alloc::{vec, vec::Vec};
use hashbrown::HashSet;

use crate::{rs_uapi::types::Pid, signals::LowSignal, task_queue::{ChildTaskTemplate, InitTaskTemplate}};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy)]
pub enum ThreadState {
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
    },
    RunningNormally
}

impl ThreadState {
    pub fn is_running_normally(&self) -> bool {
        matches!(self, ThreadState::RunningNormally)
    }
}

#[derive(Debug, Clone)]
pub struct ExecutionContext {
    pub sa_mask: HashSet<LowSignal>,
    pub processor_state: ProcessorState,
}

pub struct CancelledThread {
    pub return_value: *mut ()
}

#[derive(Debug, Clone)]
pub struct Thread {
    pub thread_state: ThreadState,
    /// must have at least one element (execution context of the thread itself)
    ///
    /// anything above the first element is the execution context of a signal handler
    pub stack_of_context: Vec<ExecutionContext>,

    pub stack_top: u64
}

impl Thread {
    pub fn signal_is_blocked(&self, signal: LowSignal) -> bool {
        self.stack_of_context.iter()
        .any(|ctx| ctx.sa_mask.contains(&signal))
    }

    pub fn handle_signal(&mut self, handle_state: ExecutionContext) {
        match self.thread_state {
            ThreadState::WaitingRead { fd_num, output_buf, num_bytes, output_num_bytes_ptr } => todo!("cancel read"),
            ThreadState::WaitingChild { child_type, status, options, output_pid } => todo!("cancel waiting for child"),
            ThreadState::WaitingThread { thread_id, retval } => todo!("cancel waiting for thread"),
            ThreadState::RunningNormally => {},
        }
        self.thread_state = ThreadState::RunningNormally;
        self.stack_of_context.push(handle_state);
    }
    pub fn current_context(&self) -> &ExecutionContext {
        self.stack_of_context.last().unwrap()
    }
    pub fn current_context_mut(&mut self) -> &mut ExecutionContext {
        self.stack_of_context.last_mut().unwrap()
    }
    /// Gets the context of the actual thread, regardless of whether a signal handler is running
    pub fn base_context_mut(&mut self) -> &mut ExecutionContext {
        self.stack_of_context.first_mut().unwrap()
    }
}

pub struct ThreadTemplate {
    pub rip: u64,
    pub stack_top: u64,
    pub integer_args: [u64; 6]
}

impl InitTaskTemplate<Thread> for ThreadTemplate {

    fn spawn(self) -> Thread {
        Thread {
            thread_state: ThreadState::RunningNormally,
            stack_of_context: vec![ExecutionContext {
                sa_mask: HashSet::new(),
                processor_state: ProcessorState::init_for_userland(self.rip, self.stack_top, self.integer_args),
            }],
            stack_top: self.stack_top
        }
    }
}

impl ChildTaskTemplate<Thread> for ThreadTemplate {
    fn spawn_with_parent(self, _parent: &Thread, _parent_id: Pid) -> Thread {
        self.spawn()
    }
}