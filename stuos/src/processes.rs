use crate::{
    file_operations::file_operations::FileOperations, kern_std::path::Path, println, rs_uapi::{
        limits::OPEN_MAX,
        syscalls::{rlim_t, rlimit},
        types::Pid,
    }, signals::{DEFAULT_ACTIONS, HighSignal, PerProcessSignals, Signal, SignalDefaultAction}, task_queue::{ChildTaskTemplate, InitTaskTemplate, TaskQueue}, threads::{CancelledThread, ExecutionContext, ProcessorState, Thread, ThreadState, ThreadTemplate}, virtual_range_tracker::{LowerHalfMemoryMap, LowerHalfMemoryMapBuilder},
};
use alloc::{boxed::Box, rc::Rc};
use core::fmt::Display;
use thiserror::Error;

impl Default for rlimit {
    fn default() -> Self {
        Self {
            rlim_cur: rlim_t::MAX,
            rlim_max: rlim_t::MAX,
        }
    }
}

pub struct ForkedProgram {
    pub file_descriptors: [Option<Rc<dyn FileOperations>>; OPEN_MAX],
    pub calling_thread: Thread,
    //must be absolute and resolved
    pub cwd: Path,
    pub memory_map: LowerHalfMemoryMap,
    pub signals: PerProcessSignals,
}

impl ChildTaskTemplate<AliveProcess> for ForkedProgram {
    fn spawn_with_parent(self, parent: &AliveProcess, parent_id: Pid) -> AliveProcess {
        AliveProcess {
            identity: ProcessIdentity {
                pgrp: parent.identity.pgrp,
                ppid: parent_id,
            },
            file_descriptors: self.file_descriptors,
            threads: TaskQueue::new_with_one(self.calling_thread),
            cwd: self.cwd,
            memory_map: self.memory_map,
            signals: self.signals
        }
    }
}

#[repr(C)]
pub struct LoadedProgram {
    //assume this pointer was leaked from a box
    pub memory_map_builder: *mut LowerHalfMemoryMapBuilder,
    pub rip: u64,
    pub integer_args: [u64; 6]
}

impl InitTaskTemplate<AliveProcess> for LoadedProgram {

    fn spawn(self) -> AliveProcess {
        let mut memory_map = unsafe { Box::from_raw(self.memory_map_builder).build() };
        let initial_thread = ThreadTemplate {
            rip: self.rip,
            stack_top: memory_map.allocate_stack() as u64,
            integer_args: self.integer_args,
        };
        AliveProcess {
            identity: ProcessIdentity { pgrp: 1, ppid: 0 },
            file_descriptors: [const { None }; _],
            cwd: Path::root(),
            threads: TaskQueue::new_with_one(initial_thread),
            memory_map,
            signals: Default::default()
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
    ZombifyMyself {exit_code: u8}
}

#[derive(Debug, Error)]
pub struct SetCwdErr(Path);
impl Display for SetCwdErr {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "path was not absolute and resolved when setting CWD: {:?}", self.0)
    }
}



pub struct AliveProcess {
    pub identity: ProcessIdentity,
    pub file_descriptors: [Option<Rc<dyn FileOperations>>; OPEN_MAX],
    pub threads: TaskQueue<Thread, CancelledThread>,
    pub signals: PerProcessSignals,
    //must be absolute and resolved
    cwd: Path,
    pub memory_map: LowerHalfMemoryMap
}

//TODO the problems is that someone could clone a file descriptor's Rc, then move the copy somewhere else, drop it, and potentially corrupt the reference count
unsafe impl Send for AliveProcess {}

impl AliveProcess {
    pub fn replace(&mut self, program: LoadedProgram) {
        let mut memory_map = unsafe { Box::from_raw(program.memory_map_builder).build() };
        let initial_thread = ThreadTemplate {
            rip: program.rip,
            stack_top: memory_map.allocate_stack() as u64,
            integer_args: program.integer_args,
        };
        *self = Self {
            identity: self.identity.clone(),
            file_descriptors: self.file_descriptors.clone(),
            cwd: self.cwd.clone(),
            threads: TaskQueue::new_with_one(initial_thread),
            memory_map,
            signals: Default::default()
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

    pub fn poll2<'a>(&'a mut self, zombie_children: impl Iterator<Item = (Pid, &'a ZombieProcess)>) -> PollResult {

        match self.signals.get_next_high_priority_signal() {
            None => {},
            Some(HighSignal::Kill) => return PollResult::ZombifyMyself { exit_code: Signal::High(HighSignal::Kill).make_exit_code() },
            Some(HighSignal::Stop) => unimplemented!(),
        }

        if let Some(signal) = self.signals.find_low_priority_signal() {
            if let Some(thread) = self.threads.find_where_mut(|th| !th.signal_is_blocked(signal)) {
                self.signals.remove_low_priority_signal(signal);
                let handler = self.signals.get_signal_handler(signal);

                if let Some(handler_fn) = handler.handler_fn {
                    //signal handler set - run the handler
                    let trampoline = handler.trampoline.unwrap() as u64;

                    let last_rsp = thread.current_context().processor_state.rsp;
                    let stack_start = last_rsp - 128;//skip red zone

                    let processor_state = ProcessorState::init_for_userland(trampoline, stack_start, [handler_fn as u64, signal.number() as u64, 0,0,0,0]);
                    thread.handle_signal(ExecutionContext {
                        sa_mask: handler.mask_while_handling,
                        processor_state,
                    });
                } else {
                    //run the default action
                    match DEFAULT_ACTIONS[signal.number() as usize] {
                        SignalDefaultAction::Term => return PollResult::ZombifyMyself { exit_code: Signal::Low(signal).make_exit_code() },
                        SignalDefaultAction::Dump => {
                            println!("TODO produce a core dump");
                            return PollResult::ZombifyMyself { exit_code: Signal::Low(signal).make_exit_code() }
                        },
                        SignalDefaultAction::Continue => unimplemented!(),
                        SignalDefaultAction::Stop => unimplemented!(),
                        SignalDefaultAction::Nothing => {},
                    }
                }
            }
        }

        let (_, thread, _) = self.threads.advance();
        match thread.thread_state {
            ThreadState::RunningNormally => PollResult::StartUserland(thread.current_context().processor_state.clone()),
            ThreadState::WaitingChild {child_type, status, options, output_pid} => {
                assert!(options == 0); //TODO options
                //TODO what if I wait for myself
                for (child_pid, proc) in zombie_children {
                    if !child_type.is_valid(self.identity.pgrp, child_pid, proc.identity.pgrp) {
                        continue;
                    } //only find acceptable children
                    assert!(!output_pid.is_null());
                    unsafe {
                        *output_pid = child_pid;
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
            ThreadState::WaitingRead {fd_num, output_buf, num_bytes, output_num_bytes_ptr} => {
                //TODO what if someone modifies the fd while I am polling
                assert!(num_bytes != 0);
                let fop = self.file_descriptors[fd_num].as_ref().unwrap();
                let result = fop.read_nonblocking(output_buf, num_bytes);
                if let Some(bytes_read) = result {
                    unsafe { *output_num_bytes_ptr = bytes_read.try_into().unwrap() }
                    self.threads.current_mut().thread_state = ThreadState::RunningNormally;
                }
                PollResult::DoNothing
            },
            ThreadState::WaitingThread { thread_id, retval } => {
                let mut zombies = self.threads.zombies();
                if let Some((&zombie_pid, zombie)) = zombies.find(|(zombie_pid, _)| **zombie_pid == thread_id) {
                    if !retval.is_null() {
                        unsafe {*retval = zombie.return_value};
                    }

                    drop(zombies);//drop the iterator, so that I can remove the zombie
                    self.threads.remove_by_id(zombie_pid);
                    self.threads.current_mut().thread_state = ThreadState::RunningNormally;
                }
                PollResult::DoNothing
            }
        }
    }
}


pub struct ZombieProcess {
    pub identity: ProcessIdentity,
    pub exit_code: u8,
}
