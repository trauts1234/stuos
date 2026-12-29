use core::{ffi::CStr, ptr::{self, write_volatile}};
use alloc::{ffi::CString, rc::Rc, string::ToString, vec::Vec};
use crate::{apic::get_uptime_ms, elf::instantiate_ELF, file_operations::{file_operations::Whence, pipe::make_pipe}, kern_std::{path::Path, string::strcpy}, println, processes::{ForkedProgram, ZombieProcess}, rs_uapi::{errno::EBADF, limits::OPEN_MAX, syscalls::{AT_FDCWD, CHDIR_SYSCALL, CLOSE_FD_SYSCALL, ChdirData, CloseFDData, DUPFD_SYSCALL, DupFdData, EXECVE_SYSCALL, EXIT_SYSCALL, ExecveData, ExitSyscallData, FORK_SYSCALL, FSTATAT_SYSCALL, FStatAtData, ForkData, GET_CWD_SYSCALL, GET_PGRP_SYSCALL, GET_PID_SYSCALL, GET_UPTIME_MS_SYSCALL, GetCwdData, GetPgrpData, GetPidData, GetUptimeMsData, ISATTY_SYSCALL, IsattyData, KILL_SYSCALL, KillData, LSEEK_FD_SYSCALL, LseekFDData, OPEN_FILE_SYSCALL, OpenFileData, PIPE_SYSCALL, PTHREAD_CREATE_SYSCALL, PTHREAD_EXIT_SYSCALL, PTHREAD_JOIN_SYSCALL, PThreadCreateData, PThreadExitData, PThreadJoinData, PipeData, READ_FD_SYSCALL, ReadFDData, SBRK_SYSCALL, SIG_BLOCK, SIG_SETMASK, SIG_UNBLOCK, SIGACTION_SYSCALL, SIGMASK_SYSCALL, SIGRETURN_SYSCALL, SbrkData, SigActionData, SigMaskData, TCGETATTR_SYSCALL, WAIT_SYSCALL, WRITE_FD_SYSCALL, WaitData, WriteFDData, YIELD_SYSCALL}}, scheduling::{queue, replace_current_process, run_next_task}, signals::{LowSignal, Signal, SignalAction, c_set_to_set, set_to_c_set}, threads::{CancelledThread, ChildType, ProcessorState, ThreadState, ThreadTemplate}, vfs::fs4::{OpenOptions, vfs_get}};

const DEBUG_SYSCALLS: bool = false;

fn run_rs<T>(f: fn(input: T) -> T, data: *mut ()) {
    unsafe {
        let ptr = data.cast::<T>();
        ptr.write_volatile(f(ptr.read()));
    }
}
fn run_rs_with_processor_state<T>(f: fn(input: T, processor_state: ProcessorState) -> T, data: *mut (), processor_state: ProcessorState) {
    unsafe {
        let ptr = data.cast::<T>();
        ptr.write_volatile(f(ptr.read(), processor_state));
    }
}

//called by the assembly stub
#[unsafe(no_mangle)]
extern "C" fn process_syscall(data: *mut (), syscall_number: u64, processor_state: *const ProcessorState) {
    let processor_state = unsafe {processor_state.read()};
    match syscall_number {
        EXIT_SYSCALL => run_rs(syscall_exit, data),
        GET_UPTIME_MS_SYSCALL => run_rs(syscall_get_uptime_ms, data),
        WRITE_FD_SYSCALL => run_rs(syscall_write_fd, data),
        OPEN_FILE_SYSCALL => run_rs(syscall_open_file, data),
        READ_FD_SYSCALL => run_rs_with_processor_state(syscall_read_fd, data, processor_state),
        LSEEK_FD_SYSCALL => run_rs(syscall_lseek_fd, data),
        CLOSE_FD_SYSCALL => run_rs(syscall_close_fd, data),
        FORK_SYSCALL => run_rs_with_processor_state(syscall_fork, data, processor_state),
        GET_PGRP_SYSCALL => run_rs(syscall_get_pgrp, data),
        GET_PID_SYSCALL => run_rs(syscall_get_pid, data),
        DUPFD_SYSCALL => run_rs(syscall_dupfd, data),
        GET_CWD_SYSCALL => run_rs(syscall_getcwd, data),
        CHDIR_SYSCALL => run_rs(syscall_chdir, data),
        EXECVE_SYSCALL => run_rs(syscall_execve, data),
        WAIT_SYSCALL => run_rs_with_processor_state(syscall_wait, data, processor_state),
        ISATTY_SYSCALL => run_rs(syscall_isatty, data),
        PIPE_SYSCALL => run_rs(syscall_pipe, data),
        FSTATAT_SYSCALL => run_rs(syscall_fstatat, data),
        SIGMASK_SYSCALL => run_rs(syscall_sigmask, data),
        SIGACTION_SYSCALL => run_rs(syscall_sigaction, data),
        KILL_SYSCALL => run_rs_with_processor_state(syscall_kill, data, processor_state),
        TCGETATTR_SYSCALL => todo!(),
        YIELD_SYSCALL => syscall_yield(processor_state),
        PTHREAD_CREATE_SYSCALL => run_rs(syscall_pthread_create, data),
        PTHREAD_EXIT_SYSCALL => run_rs(syscall_pthread_exit, data),
        PTHREAD_JOIN_SYSCALL => run_rs_with_processor_state(syscall_pthread_join, data, processor_state),
        SBRK_SYSCALL => run_rs(syscall_sbrk, data),
        SIGRETURN_SYSCALL => syscall_sigreturn(),

        x => panic!("invalid syscall {}", x)
    }
}

fn syscall_exit(data: ExitSyscallData) -> ExitSyscallData {
    if DEBUG_SYSCALLS {println!("syscall exit: exit code {}", data.exit_code);}
    queue().zombify(
        |proc| { ZombieProcess { identity: proc.identity, exit_code: data.exit_code} }
    );
    run_next_task(ptr::null())
}

//TODO this is messy
fn copy_c_string_array(array: *const *mut i8) -> Vec<CString> {
    let mut strings = Vec::new();
    let mut index = 0;
    loop {
        let string = unsafe {array.add(index).read()};
        if string.is_null() {
            return strings;
        }
        strings.push(CString::new(unsafe {CStr::from_ptr(string)}.to_bytes()).unwrap());
        index += 1;
    }
}

fn syscall_execve(data: ExecveData) -> ExecveData {
    let filename = unsafe {CStr::from_ptr(data.filename)}.to_str().unwrap();
    if DEBUG_SYSCALLS {
        println!("syscall execve: {}", filename);
    }

    let path = Path::new(filename).unwrap();
    let to_execute = {
        let q = queue();
        vfs_get(q.current().get_cwd(), path, OpenOptions {
            o_creat: false,
            o_directory: false,
            o_trunc: false,
        }).unwrap()
    };

    let argv = copy_c_string_array(data.argv);
    let envp = copy_c_string_array(data.envp);
    let mut argv_ptrs: Vec<_> = argv.iter().map(|arg| arg.as_ptr()).collect();
    let mut envp_ptrs: Vec<_> = envp.iter().map(|arg| arg.as_ptr()).collect();
    argv_ptrs.push(ptr::null_mut());
    envp_ptrs.push(ptr::null_mut());

    let loaded = unsafe {instantiate_ELF(&to_execute, argv_ptrs.as_ptr(), envp_ptrs.as_ptr())};
    replace_current_process(loaded);
    run_next_task(ptr::null())
}

fn syscall_yield(processor_state: ProcessorState) -> ! {
    if DEBUG_SYSCALLS {println!("syscall yield");}
    run_next_task(&raw const processor_state)
}

fn syscall_get_uptime_ms(_: GetUptimeMsData) -> GetUptimeMsData {
    if DEBUG_SYSCALLS {println!("syscall get uptime ms");}
    GetUptimeMsData {
        ms: unsafe {get_uptime_ms()},
    }
}

fn syscall_write_fd(mut data: WriteFDData) -> WriteFDData {
    if DEBUG_SYSCALLS {println!("syscall write fd: write {} bytes to fd {}", data.num_bytes, data.file_descriptor_number);}
    let q = queue();
    let fd = q.current().file_descriptors[data.file_descriptor_number as usize].as_ref().unwrap();
    data.num_bytes_actually_written = fd.write(data.buffer, data.num_bytes);

    data
}

fn syscall_open_file(mut data: OpenFileData) -> OpenFileData {
    let path = unsafe {CStr::from_ptr(data.path)}.to_str().unwrap();
    if DEBUG_SYSCALLS {println!("syscall open file: path: {}", path);};
    let mut q = queue();
    let cwd = q.current().get_cwd();
    let path = Path::new(path).unwrap();
    let open_flags = OpenOptions::from(data.open_flags);
    let file = vfs_get(cwd, path, open_flags).unwrap();
    let file = file.vnode.operations.open.unwrap()(file);
    let (fd_number, free_fd) = q.current_mut().find_free_fd(0).unwrap();
    *free_fd = Some(file.into());
    data.output_file_descriptor_number = fd_number.try_into().unwrap();

    data
}

fn syscall_read_fd(data: ReadFDData, processor_state: ProcessorState) -> ReadFDData {
    if DEBUG_SYSCALLS {println!("syscall read fd: read up to {} bytes from fd {}", data.num_bytes, data.file_descriptor_number);}
    let mut q = queue();
    let curr_thread = q.current_mut().threads.current_mut();
    assert!(curr_thread.thread_state.is_running_normally());
    curr_thread.thread_state = ThreadState::WaitingRead {
        fd_num: data.file_descriptor_number.try_into().unwrap(),
        output_buf: data.buffer,
        num_bytes: data.num_bytes,
        output_num_bytes_ptr: data.num_bytes_actually_read
    };
    drop(q);
    run_next_task(&raw const processor_state);
}

fn syscall_lseek_fd(mut data: LseekFDData) -> LseekFDData {
    if DEBUG_SYSCALLS {println!("syscall lseek fd: offset {} in fd {}. whence: {}", data.offset, data.file_descriptor_number, data.whence);}
    let q = queue();
    let file_operations = q.current().file_descriptors[data.file_descriptor_number as usize].as_ref().unwrap();
    let whence: Whence = data.whence.try_into().unwrap();
    data.actual_offset = file_operations.lseek(data.offset, whence);

    data
}

fn syscall_close_fd(mut data: CloseFDData) -> CloseFDData {
    if DEBUG_SYSCALLS {println!("syscall close fd: fd {}", data.file_descriptor_number);}
    let removed_fd = queue().current_mut().file_descriptors[data.file_descriptor_number as usize].take().is_some();
    if !removed_fd {
        data.err = EBADF;
    }
    data
}

fn syscall_fork(data: ForkData, current_state: ProcessorState) -> ForkData {
    if DEBUG_SYSCALLS {println!("syscall fork:");}
    let mut q = queue();
    let curr = q.current();

    //now here's a mad bit - data.pid is a userspace pointer, so changing CR3 will cause the same pointer to point to a different page
    let new_memory_map = curr.memory_map.clone();
    unsafe {
        new_memory_map.activate();
        write_volatile(data.pid, 0);//give child 0
    } 

    //copy the current thread, with the newest version of the processor state we have
    let mut child_thread = curr.threads.current().clone();
    child_thread.current_context_mut().processor_state = current_state;
    assert!(child_thread.stack_of_context.len() == 1, "does this assertion need to be here? what would happen if I removed it?");

    let child = ForkedProgram {
        file_descriptors: curr.file_descriptors.clone(),
        calling_thread: child_thread,
        cwd: curr.get_cwd().clone(),
        memory_map: new_memory_map,
        signals: curr.signals.clone_for_fork()
    };

    let child_pid = q.push(child);

    //now write the pid back to the original process and return
    unsafe {
        q.current().memory_map.activate();
        write_volatile(data.pid, child_pid);// pass the child's PID to the parent
    }

    data
}

fn syscall_get_pgrp(_: GetPgrpData) -> GetPgrpData {
    if DEBUG_SYSCALLS {println!("syscall get pgrp:");}
    GetPgrpData {
        result: queue().current().identity.pgrp
    }
}

fn syscall_get_pid(_: GetPidData) -> GetPidData {
    if DEBUG_SYSCALLS {println!("syscall get pid:");}
    GetPidData { result: queue().current_pid()}
}

fn syscall_dupfd(mut data: DupFdData) -> DupFdData {
    if DEBUG_SYSCALLS {println!("syscall dupfd: fd {} => fd>={}", data.fildes, data.min_new_fd);}
    assert!(data.min_new_fd >= 0 && (data.min_new_fd as usize) < OPEN_MAX);
    assert!(data.fildes >= 0 && (data.fildes as usize) < OPEN_MAX);

    let mut q = queue();
    let original_clone = q.current().file_descriptors[data.fildes as usize].as_ref().unwrap().clone();
    let (result_fd, new_fd_location) = q.current_mut().find_free_fd(data.min_new_fd.try_into().unwrap()).unwrap();
    *new_fd_location = Some(original_clone);
    data.result_fd = result_fd.try_into().unwrap();

    data
}

fn syscall_getcwd(data: GetCwdData) -> GetCwdData {
    if DEBUG_SYSCALLS {println!("syscall getcwd: {} bytes into {:p}", data.size, data.buf)}

    let path = queue().current().get_cwd().to_string() + "\0";
    assert!(path.len() < data.size.try_into().unwrap());
    let path = CString::from_vec_with_nul(path.into_bytes()).unwrap();
    unsafe {
        strcpy(data.buf, path.as_ptr());
    }

    data
}

fn syscall_chdir(data: ChdirData) -> ChdirData {
    let path = unsafe {CStr::from_ptr(data.path).to_str().unwrap()};
    let path = Path::new(path).unwrap();
    if DEBUG_SYSCALLS {println!("syscall chdir: {:?}", path);}
    queue().current_mut().set_cwd(path).unwrap();
    data
}

fn syscall_wait(data: WaitData, state: ProcessorState) -> WaitData {
    if DEBUG_SYSCALLS {println!("syscall wait: for pid {}", data.pid);}
    let mut q = queue();
    let curr_thread = q.current_mut().threads.current_mut();
    assert!(curr_thread.thread_state.is_running_normally());
    curr_thread.thread_state = ThreadState::WaitingChild {
        child_type: ChildType::from_pid(data.pid),
        status: data.status,
        options: data.options,
        output_pid: data.output_pid,
    };

    drop(q);
    run_next_task(&raw const state);
}

fn syscall_isatty(mut data: IsattyData) -> IsattyData {
    if DEBUG_SYSCALLS {println!("syscall isatty on fd {}", data.fd);}
    data.result = queue().current().file_descriptors[data.fd as usize].as_ref().unwrap().isatty().into();
    
    data
}

fn syscall_pipe(_: PipeData) -> PipeData {
    if DEBUG_SYSCALLS {println!("syscall pipe:");}

    let (pipe_in, pipe_out) = make_pipe();
    let mut q = queue();
    let current = q.current_mut();

    let (fd_a, file) = current.find_free_fd(0).unwrap();
    *file = Some(Rc::new(pipe_in));
    let (fd_b, file) = current.find_free_fd(fd_a+1).unwrap();
    *file = Some(Rc::new(pipe_out));

    PipeData {
        fd_a: fd_a.try_into().unwrap(),
        fd_b: fd_b.try_into().unwrap()
    }
}

fn syscall_fstatat(mut data: FStatAtData) -> FStatAtData {
    let path = unsafe {CStr::from_ptr(data.path).to_str().unwrap()};
    let path = Path::new(path).unwrap();
    if DEBUG_SYSCALLS {println!("syscall fstatat on {:?} with dirfd as {}", path, data.dirfd);}
    let q = queue();
    let curr = q.current();
    let relative_to =
        if data.dirfd == AT_FDCWD {
            &curr.get_cwd()
        } else {
            &curr.file_descriptors[data.dirfd as usize].as_ref().unwrap().get_path_to_underlying().unwrap()
        };

    let x = vfs_get(relative_to, path, OpenOptions {
        o_creat: false,
        o_directory: false,
        o_trunc: false,
    }).unwrap();
    
    let stat = unsafe {(x.vnode.operations.stat_file.unwrap())(x.vnode.id)};
    data.result = stat;

    data
}

fn syscall_sigmask(mut data: SigMaskData) -> SigMaskData {
    let mut q = queue();
    let curr_sigmask = &mut q.current_mut().threads.current_mut().base_context_mut().sa_mask;

    data.oldset = set_to_c_set(&curr_sigmask);

    if !data.set.is_null() {
        let set = c_set_to_set(unsafe { data.set.read() });
        match data.how {
            SIG_BLOCK   => *curr_sigmask |= &set,
            SIG_SETMASK => *curr_sigmask = set,
            SIG_UNBLOCK => *curr_sigmask -= &set,
            x => panic!("invalid 'how' in sigmask syscall: {}", x)
        }
    }

    data
}

fn syscall_sigaction(mut data: SigActionData) -> SigActionData {
    let mut q = queue();
    let curr_signals = &mut q.current_mut().signals;

    let signal_number = LowSignal::from_repr(data.signal_number).unwrap();

    //save the old signal handler
    data.old_handler = curr_signals.get_signal_handler(signal_number).into();
    //if required, set a new signal handler
    if let Some(handler) = unsafe { data.handler.as_ref() } {
        let handler = SignalAction::new(*handler, data.trampoline, signal_number);
        curr_signals.set_signal_handler(handler, signal_number);
    }

    data
}

fn syscall_kill(data: KillData, state: ProcessorState) -> KillData {
    let mut q = queue();
    let target = q.find_mut(data.pid).unwrap();
    let signal = Signal::from_repr(data.sig).unwrap();
    target.signals.send_signal(signal);

    //run next task, to ensure that kill() doesn't return just yet if the thread that called kill is the thread that received the signal
    //"If the value of pid causes sig to be generated for the sending process, and if sig is not blocked for the calling thread" ... "either sig or at least one pending unblocked signal shall be delivered to the sending thread before kill() returns."
    drop(q);
    run_next_task(&state);
}

fn syscall_pthread_create(mut data: PThreadCreateData) -> PThreadCreateData {
    if DEBUG_SYSCALLS {println!("syscall pthread_create: {:?}", data)}

    let mut q = queue();
    let curr = q.current_mut();

    let new_stack = curr.memory_map.allocate_stack() as u64;
    let new_pid = curr.threads.push(ThreadTemplate {
        rip: data.pthread_wrapper.unwrap() as u64,
        stack_top: new_stack,
        integer_args: [data.start_routine.unwrap() as u64, data.arg as u64, 0,0,0,0],
    });

    data.tid_out = new_pid;
    data
}

fn syscall_pthread_exit(data: PThreadExitData) -> PThreadExitData {
    let mut q = queue();
    let mut zombified_thread = None;
    q.current_mut().threads.zombify(|thread| {
        zombified_thread = Some(thread);
        CancelledThread{
            return_value: data.return_value.cast()
        }
    });
    let zombified_thread = zombified_thread.unwrap();
    if zombified_thread.stack_of_context.len() != 1 {
        panic!("pthread_exit called in a signal handler? this will break stuff, so I will just crash here");
    }
    q.current_mut().memory_map.free_stack(zombified_thread.stack_top as *mut ());

    //TODO what if all the threads are now zombie?
    let _ = q.current();//this should crash

    drop(q);
    run_next_task(ptr::null())
}

fn syscall_pthread_join(data: PThreadJoinData, state: ProcessorState) -> PThreadJoinData {
    queue().current_mut().threads.current_mut().thread_state = ThreadState::WaitingThread {
        thread_id: data.tid,
        retval: data.retval.cast()
    };

    run_next_task(&state);
}

fn syscall_sbrk(mut data: SbrkData) -> SbrkData {
    if DEBUG_SYSCALLS {println!("syscall sbrk: offset {}", data.increment)}
    let mut q = queue();
    let curr = q.current_mut();
    data.output = curr.memory_map.get_brk().cast();
    
    match data.increment {
        0 => {},
        1.. => {
            let increment = data.increment as usize;
            curr.memory_map.increase_brk(increment);
        }
        ..=-1 => {
            let decrease = -data.increment as usize;
            curr.memory_map.decrease_brk(decrease);
        }
    }

    data
}

fn syscall_sigreturn() -> ! {
    let mut q = queue();
    let curr = q.current_mut().threads.current_mut();

    assert!(curr.stack_of_context.len() > 1);//must be in a signal handler
    assert!(curr.thread_state.is_running_normally());
    curr.stack_of_context.pop();
    drop(q);
    run_next_task(ptr::null())
}