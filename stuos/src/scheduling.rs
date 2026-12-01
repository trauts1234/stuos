use crate::{memory::set_pml4_phys, processes::{LoadedProgram, PollResult, Process, ProcessorState, WaitingState}, rs_uapi::types::Pid, task_queue::TaskQueue};
use spin::{Mutex, MutexGuard};

unsafe extern "C" {
    fn start_userland(processor_state: *const ProcessorState) -> !;
}

//the front element is the currently running process
static PROCESSES_QUEUE: Mutex<TaskQueue<Process>> = Mutex::new(TaskQueue::new());

pub fn queue<'a>() -> MutexGuard<'a, TaskQueue<Process>>{
    PROCESSES_QUEUE.try_lock().unwrap()
}

#[unsafe(no_mangle)]
pub extern "C" fn add_new_process(program: LoadedProgram) -> Pid {
    queue().push(program)
}

/// Called by an assembly interrupt handler
/// If you have just killed the current process, you can pass NULL here
#[unsafe(no_mangle)]
pub extern "C" fn run_next_task(interrupted_processor_state: *const ProcessorState) -> ! {
    let mut q = queue();

    if !interrupted_processor_state.is_null() {
        unsafe{q.current_mut().curr_thread_mut().paused_state = *interrupted_processor_state;}
    }

    loop {
        //move the previous process to the back
        let prev = q.order.pop_front().unwrap();
        q.order.push_back(prev);

        let curr = q.current();
        let curr_pid = q.current_pid();
        unsafe {set_pml4_phys(curr.page_table_root)};

        let children = q.processes.iter()
            .filter(|(_, proc)| proc.identity.ppid == curr_pid)
            .map(|(&pid, proc)| (pid, proc));
        let result = curr.poll(children);

        match result {
            PollResult::DoNothing => {},
            PollResult::StartUserland(processor_state) => unsafe {
                drop(q);
                start_userland(&processor_state);
            },
            PollResult::HandleWaiting { remove_zombie } => {
                q.current_mut().curr_thread_mut().waiting_state = None;
                if let Some(pid) = remove_zombie {
                    q.processes.remove(&pid).unwrap();

                    let (index, _) = q.order.iter().enumerate().find(|(_,x)| **x == pid).unwrap();
                    q.order.swap_remove_back(index).unwrap();
                }
            },
        }
        
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn set_current_as_zombie(exit_code: u8) {
    queue().current_mut().curr_thread_mut().waiting_state = Some(WaitingState::AmZombie { exit_code })
}
#[unsafe(no_mangle)]
pub extern "C" fn replace_current_process(program: LoadedProgram) {
    let mut q = queue();
    q.current_mut().replace(program);
}