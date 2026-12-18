use core::{ffi::CStr, ptr::{self, write_volatile}};
use alloc::{ffi::CString, rc::Rc, string::ToString, vec::Vec};
use crate::{apic::get_uptime_ms, file_operations::{file::OpenFile, file_operations::Whence, pipe::make_pipe}, kern_std::{path::Path, string::strcpy}, memory::allocate_ram_page, println, processes::{AllocateLimitResult, CancelledThread, ChildType, ForkedProgram, LoadedProgram, ProcessorState, Thread, WaitingState}, rs_uapi::{errno::ENOMEM, limits::OPEN_MAX, page_size::PAGE_SIZE, syscalls::{CHDIR_SYSCALL, CLOSE_FD_SYSCALL, ChdirData, CloseFDData, DUPFD_SYSCALL, DupFdData, EXECVE_SYSCALL, ExecveData, FORK_SYSCALL, ForkData, GET_CWD_SYSCALL, GET_HEAP_START_SYSCALL, GET_PGRP_SYSCALL, GET_PID_SYSCALL, GET_UPTIME_MS_SYSCALL, GETRLIMIT_SYSCALL, GetCwdData, GetHeapStartData, GetPgrpData, GetPidData, GetRLimitData, GetUptimeMsData, HALT_SYSCALL, HaltSyscallData, ISATTY_SYSCALL, IsattyData, KILL_SYSCALL, LSEEK_FD_SYSCALL, LseekFDData, OPEN_FILE_SYSCALL, OpenFileData, PIPE_SYSCALL, PTHREAD_CREATE_SYSCALL, PTHREAD_EXIT_SYSCALL, PTHREAD_JOIN_SYSCALL, PThreadCreateData, PThreadExitData, PThreadJoinData, PipeData, READ_FD_SYSCALL, REQUEST_PAGE_SYSCALL, RLIMIT_DATA, ReadFDData, RequestPageData, SETRLIMIT_SYSCALL, SETSIGNALHANDLER_SYSCALL, SIGPROCMASK_SYSCALL, STAT_SYSCALL, SetRLimitData, StatData, TCGETATTR_SYSCALL, WAIT_SYSCALL, WRITE_FD_SYSCALL, WaitData, WriteFDData, YIELD_SYSCALL}}, scheduling::{queue, replace_current_process, run_next_task}, task_queue::ChildTaskTemplate, vfs::fs2::{OpenOptions, VNode, rs_vfs_get}};

const DEBUG_SYSCALLS: bool = false;

unsafe extern "C" {
    fn instantiate_ELF(exe: VNode, argv: *const *mut i8, envp: *const *mut i8) -> LoadedProgram;
}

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
        HALT_SYSCALL => syscall_halt(unsafe {data.cast::<HaltSyscallData>().read()}),
        GET_UPTIME_MS_SYSCALL => run_rs(syscall_get_uptime_ms, data),
        REQUEST_PAGE_SYSCALL => run_rs(syscall_request_page, data),
        GET_HEAP_START_SYSCALL => run_rs(syscall_get_heap_start, data),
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
        STAT_SYSCALL => run_rs(syscall_stat, data),
        SIGPROCMASK_SYSCALL => todo!(),
        SETSIGNALHANDLER_SYSCALL => todo!(),
        KILL_SYSCALL => todo!(),
        TCGETATTR_SYSCALL => todo!(),
        SETRLIMIT_SYSCALL => run_rs(syscall_setrlimit, data),
        GETRLIMIT_SYSCALL => run_rs(syscall_getrlimit, data),
        YIELD_SYSCALL => syscall_yield(processor_state),
        PTHREAD_CREATE_SYSCALL => run_rs(syscall_pthread_create, data),
        PTHREAD_EXIT_SYSCALL => run_rs(syscall_pthread_exit, data),
        PTHREAD_JOIN_SYSCALL => run_rs_with_processor_state(syscall_pthread_join, data, processor_state),

        x => panic!("invalid syscall {}", x)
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
            rs_vfs_get(q.current().get_cwd(), path, OpenOptions {
                o_creat: false,
                o_directory: false,
                o_trunc: false,
            }).unwrap()
        };

        let argv = copy_c_string_array(data.argv);
        let envp = copy_c_string_array(data.envp);
        let mut argv_ptrs: Vec<_> = argv.iter().map(|arg| arg.as_ptr().cast_mut()).collect();
        let mut envp_ptrs: Vec<_> = envp.iter().map(|arg| arg.as_ptr().cast_mut()).collect();
        argv_ptrs.push(ptr::null_mut());
        envp_ptrs.push(ptr::null_mut());

        let loaded = unsafe {instantiate_ELF(to_execute, argv_ptrs.as_ptr(), envp_ptrs.as_ptr())};
        replace_current_process(loaded);
        run_next_task(ptr::null())
    }
}

fn syscall_halt(data: HaltSyscallData) -> ! {
    if DEBUG_SYSCALLS {println!("syscall halt: exit code {}", data.exit_code);}
    crate::scheduling::set_current_as_zombie(data.exit_code);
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

fn syscall_request_page(data: RequestPageData) -> RequestPageData {
    if DEBUG_SYSCALLS {println!("syscall request page: {:#}", data.page_virt_addr.addr())}
    let mut q = queue();
    let memory_limit = q.current_mut().rlimit_mut(RLIMIT_DATA);

    let alloc_result = memory_limit.try_allocate(PAGE_SIZE.try_into().unwrap(), || {
        unsafe {allocate_ram_page(data.page_virt_addr, false);}
        Ok(())
    });

    match alloc_result {
        AllocateLimitResult::Success(()) => RequestPageData { page_virt_addr: data.page_virt_addr, err: 0 },
        AllocateLimitResult::AboveLimit |
        AllocateLimitResult::Error(()) => RequestPageData { page_virt_addr: data.page_virt_addr, err: ENOMEM }
    }
}

fn syscall_get_heap_start(_: GetHeapStartData) -> GetHeapStartData {
    if DEBUG_SYSCALLS {println!("syscall get heap start:");}
    GetHeapStartData {
        output: queue().current().memory_map.get_heap_start().cast()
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
    let file = OpenFile::new(rs_vfs_get(cwd, path, open_flags).unwrap());
    let (fd_number, free_fd) = q.current_mut().find_free_fd(0).unwrap();
    *free_fd = Some(Rc::new(file));
    data.output_file_descriptor_number = fd_number.try_into().unwrap();

    data
}

fn syscall_read_fd(data: ReadFDData, processor_state: ProcessorState) -> ReadFDData {
    if DEBUG_SYSCALLS {println!("syscall read fd: read up to {} bytes from fd {}", data.num_bytes, data.file_descriptor_number);}
    let mut q = queue();
    let curr_thread = q.current_mut().threads.current_mut();
    assert!(curr_thread.waiting_state.is_none());
    curr_thread.waiting_state = Some(WaitingState::WaitingRead {
        fd_num: data.file_descriptor_number.try_into().unwrap(),
        output_buf: data.buffer,
        num_bytes: data.num_bytes,
        output_num_bytes_ptr: data.num_bytes_actually_read
    });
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

fn syscall_close_fd(data: CloseFDData) -> CloseFDData {
    if DEBUG_SYSCALLS {println!("syscall close fd: fd {}", data.file_descriptor_number);}
    queue().current_mut().file_descriptors[data.file_descriptor_number as usize].take().unwrap();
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

    let child = ForkedProgram {
        file_descriptors: curr.file_descriptors.clone(),
        calling_thread: Thread {
            paused_state: current_state,
            waiting_state: None,
            stack_top: curr.threads.current().stack_top
        },
        cwd: curr.get_cwd().clone(),
        memory_limit: curr.memory_limit,
        memory_map: new_memory_map,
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
    assert!(curr_thread.waiting_state.is_none());
    curr_thread.waiting_state = Some(WaitingState::WaitingChild {
        child_type: ChildType::from_pid(data.pid),
        status: data.status,
        options: data.options,
        output_pid: data.output_pid,
    });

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

fn syscall_stat(mut data: StatData) -> StatData {
    let path = unsafe {CStr::from_ptr(data.path).to_str().unwrap()};
    let path = Path::new(path).unwrap();
    if DEBUG_SYSCALLS {println!("syscall stat on {:?}", path);}
    let q = queue();
    let cwd = q.current().get_cwd();
    let x = rs_vfs_get(cwd, path, OpenOptions {
        o_creat: false,
        o_directory: false,
        o_trunc: false,
    }).unwrap();
    
    let stat = unsafe {(x.stat_file.unwrap())(x.id)};
    data.result = stat;

    data
}

fn syscall_setrlimit(data: SetRLimitData) -> SetRLimitData {
    if DEBUG_SYSCALLS {println!("syscall setrlimit: {:?}", data)}
    queue().current_mut().rlimit_mut(data.resource).try_update(&data.limit);

    data
}
fn syscall_getrlimit(mut data: GetRLimitData) -> GetRLimitData {
    if DEBUG_SYSCALLS {println!("syscall getrlimit: {:?}", data)}
    data.limit = queue().current().rlimit(data.resource).limit;

    data
}

struct NewPthread {
    data: PThreadCreateData,
    stack: u64
}
impl ChildTaskTemplate<Thread> for NewPthread {
    fn spawn_with_parent(self, _parent: &Thread, _parent_id: crate::rs_uapi::types::Pid) -> Thread {
        Thread {
            paused_state: ProcessorState::init_for_userland(self.data.pthread_wrapper.unwrap() as u64, self.stack, [self.data.start_routine.unwrap() as u64, self.data.arg as u64, 0,0,0,0]),
            waiting_state: None,
            stack_top: self.stack,
        }
    }
}

fn syscall_pthread_create(mut data: PThreadCreateData) -> PThreadCreateData {
    if DEBUG_SYSCALLS {println!("syscall pthread_create: {:?}", data)}

    let mut q = queue();
    let curr = q.current_mut();

    let new_pid = curr.threads.push(NewPthread {
        data: data.clone(),
        stack: curr.memory_map.allocate_stack() as u64,
    });

    data.tid_out = new_pid;
    data
}

fn syscall_pthread_exit(data: PThreadExitData) -> PThreadExitData {
    let mut q = queue();
    let mut stack_top = 0;
    q.current_mut().threads.zombify(|thread| {
        stack_top = thread.stack_top;
        CancelledThread{
            return_value: data.return_value.cast()
        }
    });
    assert!(stack_top != 0);
    q.current_mut().memory_map.free_stack(stack_top as *mut ());

    //TODO what if all the threads are now zombie?

    drop(q);
    run_next_task(ptr::null())
}

fn syscall_pthread_join(data: PThreadJoinData, state: ProcessorState) -> PThreadJoinData {
    queue().current_mut().threads.current_mut().waiting_state = Some(WaitingState::WaitingThread {
        thread_id: data.tid,
        retval: data.retval.cast()
    });


    run_next_task(&raw const state);
}