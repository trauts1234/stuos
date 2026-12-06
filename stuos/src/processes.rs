use crate::{
    file_operations::{
        file_operations::FileOperations,
        stdio::{StdinFileOperations, StdoutFileOperations},
    },
    kern_std::path::Path,
    memory::{get_pml4_phys, remove_virtual_addressing, set_pml4_phys},
    rs_uapi::{
        limits::OPEN_MAX,
        syscalls::{RLIMIT_DATA, rlim_t, rlimit},
        types::Pid,
    },
    task_queue::{TaskQueue, TaskTemplate},
};
use alloc::rc::Rc;
use core::{ffi::c_void, fmt::Display};
use thiserror::Error;

impl Default for rlimit {
    fn default() -> Self {
        Self {
            rlim_cur: rlim_t::MAX,
            rlim_max: rlim_t::MAX,
        }
    }
}

#[derive(Default, Clone, Copy, Debug)]
#[repr(C)]
pub struct LimitData {
    pub current_value: rlim_t,
    pub limit: rlimit,
}

pub enum AllocateLimitResult<S, E> {
    //limit usage was increased, and closure was successful
    Success(S),
    //limit was hit, and closure wasn't run
    AboveLimit,
    //limit left unchanged as closure failed
    Error(E),
}

impl LimitData {
    pub fn try_allocate<S, E, F>(&mut self, increase: rlim_t, f: F) -> AllocateLimitResult<S, E>
    where
        F: FnOnce() -> Result<S, E>,
    {
        let new_value = self.current_value.checked_add(increase).unwrap();

        if new_value > self.limit.rlim_cur {
            AllocateLimitResult::AboveLimit
        } else {
            //limit can be raised, so try and run the closure
            match f() {
                Ok(x) => {
                    self.current_value = new_value;
                    AllocateLimitResult::Success(x)
                }
                Err(x) => AllocateLimitResult::Error(x),
            }
        }
    }
    pub fn try_update(&mut self, new_limit: &rlimit) {
        assert!(new_limit.rlim_max <= self.limit.rlim_max);
        self.limit.rlim_max = new_limit.rlim_max;

        assert!(new_limit.rlim_cur <= self.limit.rlim_max);
        self.limit.rlim_cur = new_limit.rlim_cur;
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
}

#[repr(C)]
pub struct LoadedProgram {
    pub heap_start: *mut (),
    pub page_table_root: u64, //or usize?
    pub initial_state: ProcessorState,
}

impl TaskTemplate<AliveProcess> for LoadedProgram {
    fn spawn_with_parent(self, parent: &AliveProcess, parent_id: Pid) -> AliveProcess {
        AliveProcess {
            identity: ProcessIdentity {
                pgrp: parent.identity.pgrp,
                ppid: parent_id,
            },
            heap_start: self.heap_start,
            file_descriptors: parent.file_descriptors.clone(),
            page_table_root: self.page_table_root,
            cwd: parent.cwd.clone(),
            memory_limit: parent.memory_limit,
            threads: TaskQueue::new_with_one(ThreadTemplate::new(self.initial_state)),
        }
    }

    fn spawn(self) -> AliveProcess {
        AliveProcess {
            identity: ProcessIdentity { pgrp: 1, ppid: 0 },
            heap_start: self.heap_start,
            file_descriptors: default_fd(),
            page_table_root: self.page_table_root,
            cwd: Path::root(),
            memory_limit: Default::default(),
            threads: TaskQueue::new_with_one(ThreadTemplate::new(self.initial_state)),
        }
    }
}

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
pub struct ProcessIdentity {
    // pub pid: Pid,
    pub pgrp: Pid,
    pub ppid: Pid,
}

pub enum PollResult {
    //either the poller managed to do the task, or there was nothing to do
    DoNothing,
    StartUserland(ProcessorState),
    RemoveZombie { pid: Pid },
}

#[derive(Debug, Error)]
pub struct SetCwdErr(Path);
impl Display for SetCwdErr {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "path was not absolute and resolved when setting CWD: {:?}", self.0)
    }
}

pub struct CancelledThread {
    exit_code: u8,
}

#[derive(Debug)]
pub struct Thread {
    pub paused_state: ProcessorState,
    pub waiting_state: Option<WaitingState>,
}

pub struct ThreadTemplate {
    processor_state: ProcessorState,
}

impl ThreadTemplate {
    pub fn new(processor_state: ProcessorState) -> Self {
        Self { processor_state }
    }
}

impl TaskTemplate<Thread> for ThreadTemplate {
    fn spawn_with_parent(self, _parent: &Thread, _parent_id: Pid) -> Thread {
        self.spawn()
    }

    fn spawn(self) -> Thread {
        Thread {
            paused_state: self.processor_state,
            waiting_state: None,
        }
    }
}

pub struct AliveProcess {
    pub identity: ProcessIdentity,
    /// PAGE_SIZE aligned, represents where the ELF's heap starts - This is only to tell the ELF if they request this information via syscall
    pub heap_start: *mut (),
    pub file_descriptors: [Option<Rc<dyn FileOperations>>; OPEN_MAX],
    pub page_table_root: u64, //or usize?
    pub threads: TaskQueue<Thread, CancelledThread>,
    //TODO signals
    //must be absolute and resolved
    cwd: Path,
    pub memory_limit: LimitData,
}

impl AliveProcess {
    pub fn replace(&mut self, program: LoadedProgram) {
        *self = Self {
            identity: self.identity.clone(),
            heap_start: program.heap_start,
            file_descriptors: self.file_descriptors.clone(),
            page_table_root: program.page_table_root,
            cwd: self.cwd.clone(),
            memory_limit: self.memory_limit,
            threads: TaskQueue::new_with_one(ThreadTemplate::new(program.initial_state)),
        }
    }

    pub fn get_cwd(&self) -> &Path {
        &self.cwd
    }
    pub fn set_cwd(&mut self, cwd: Path) -> Result<(), SetCwdErr> {
        if !cwd.resolved() || !cwd.absolute() {
            return Err(SetCwdErr(cwd));
        }
        self.cwd = cwd;
        Ok(())
    }
    pub fn find_free_fd(
        &mut self,
        minimum: usize,
    ) -> Result<(usize, &mut Option<Rc<dyn FileOperations>>), ()> {
        for (i, item) in self.file_descriptors.iter_mut().enumerate() {
            if item.is_none() && i >= minimum {
                return Ok((i, item));
            }
        }
        Err(())
    }

    pub fn rlimit_mut(&mut self, resource: i32) -> &mut LimitData {
        match resource.try_into().unwrap() {
            RLIMIT_DATA => &mut self.memory_limit,
            x => panic!("invalid resource {}", x),
        }
    }
    pub fn rlimit(&self, resource: i32) -> &LimitData {
        match resource.try_into().unwrap() {
            RLIMIT_DATA => &self.memory_limit,
            x => panic!("invalid resource {}", x),
        }
    }

    pub fn poll2<'a>(&'a mut self, zombie_children: impl Iterator<Item = (Pid, &'a ZombieProcess)>) -> PollResult {
        let (_, thread, _) = self.threads.advance();
        match thread.waiting_state {
            None => PollResult::StartUserland(thread.paused_state.clone()),
            Some(WaitingState::WaitingChild {child_type, status, options, output_pid}) => {
                assert!(options == 0); //TODO options
                //TODO what if I wait for myself
                for (child_pid, proc) in zombie_children {
                    if !child_type.is_valid(self.identity.pgrp, child_pid, proc.identity.pgrp) {
                        continue;
                    } //only find acceptable children
                    assert!(!output_pid.is_null());
                    unsafe {
                        *output_pid = proc.exit_code.into();
                    }
                    if !status.is_null() {
                        unsafe { *status = proc.exit_code as i32 }
                    }
                    return PollResult::RemoveZombie {
                        pid: child_pid,
                    };
                }
                PollResult::DoNothing
            }
            Some(WaitingState::WaitingRead {fd_num, output_buf, num_bytes, output_num_bytes_ptr}) => {
                //TODO what if someone modifies the fd while I am polling
                let fop = self.file_descriptors[fd_num].as_ref().unwrap();
                let result = fop.read_nonblocking(output_buf, num_bytes);
                if let Some(bytes_read) = result {
                    unsafe { *output_num_bytes_ptr = bytes_read.try_into().unwrap() }
                    self.threads.current_mut().waiting_state.take();
                }
                PollResult::DoNothing
            }
        }
    }
}

//can I be sure this send is OK? perhaps heap_start should just be usize
unsafe impl Send for AliveProcess {}

impl Drop for AliveProcess {
    fn drop(&mut self) {
        //remove page tables
        unsafe {
            let pt = get_pml4_phys();
            set_pml4_phys(self.page_table_root);
            remove_virtual_addressing();
            set_pml4_phys(pt);
        }

        //file descriptors are dropped implicitly
    }
}

pub struct ZombieProcess {
    pub identity: ProcessIdentity,
    pub exit_code: u8,
}

// impl Process {

//     pub fn poll2<'a>(&'a self, children: impl IntoIterator<Item=(Pid, &'a Process)>) -> PollResult {
//         match &self.data {
//             ProcessData::Alive(alive_process) => {
//                 todo!()
//             },
//             ProcessData::Zombie { exit_code } => PollResult::DoNothing,
//         }
//     }

//TODO I now need to handle cancelled threads, and the new way of storing a zombie process
// pub fn poll<'a>(&'a self, children: impl IntoIterator<Item=(Pid, &'a Process)>) -> PollResult {
//     match self.threads.waiting_state {
//         None => {
//             PollResult::StartUserland(self.threads.paused_state)
//         },
//         Some(WaitingState::WaitingRead { fd_num, output_buf, num_bytes, output_num_bytes_ptr }) => {
//             let fop = self.file_descriptors[fd_num].as_ref().unwrap();
//             let result = fop.read_nonblocking(output_buf, num_bytes);
//             if let Some(bytes_read) = result {
//                 unsafe {*output_num_bytes_ptr = bytes_read.try_into().unwrap()}
//                 PollResult::HandleWaiting { remove_zombie: None }
//             } else {
//                 PollResult::DoNothing
//             }
//         }
//         Some(WaitingState::WaitingChild {child_type, status, options, output_pid }) => {
//             assert!(options == 0);//TODO options
//             //TODO what if I wait for myself
//             for (child_pid, proc) in children {
//                 if !child_type.is_valid(self.identity.pgrp, child_pid, proc.identity.pgrp) {continue;}//only find acceptable children
//                 if let Some(WaitingState::AmZombie { exit_code }) = proc.threads.waiting_state {
//                     assert!(!output_pid.is_null());
//                     unsafe {*output_pid = exit_code.into();}
//                     if !status.is_null() {
//                         unsafe {*status = exit_code as i32}
//                     }
//                     return PollResult::HandleWaiting { remove_zombie: Some(child_pid) };
//                 }
//             }
//             PollResult::DoNothing
//         }
//         Some(WaitingState::AmZombie { .. }) => {PollResult::DoNothing}
//     }
// }
// }

fn default_fd() -> [Option<Rc<dyn FileOperations>>; OPEN_MAX] {
    let mut result: [Option<Rc<dyn FileOperations>>; OPEN_MAX] = [const { None }; OPEN_MAX];
    //stdin
    result[0] = Some(Rc::new(StdinFileOperations {}));
    //stdout
    result[1] = Some(Rc::new(StdoutFileOperations {}));
    //stderr
    result[2] = Some(Rc::new(StdoutFileOperations {}));

    result
}
