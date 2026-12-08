use crate::{processes::{AliveProcess, LoadedProgram, PollResult, ProcessorState, ZombieProcess}, rs_uapi::types::Pid, task_queue::TaskQueue};
use spin::{Mutex, MutexGuard};

unsafe extern "C" {
    fn start_userland(processor_state: *const ProcessorState) -> !;
}

//the front element is the currently running process
static PROCESSES_QUEUE: Mutex<TaskQueue<AliveProcess, ZombieProcess>> = Mutex::new(TaskQueue::new());

pub fn queue<'a>() -> MutexGuard<'a, TaskQueue<AliveProcess, ZombieProcess>>{
    PROCESSES_QUEUE.try_lock().unwrap()
}

#[unsafe(no_mangle)]
pub extern "C" fn set_init_process(program: LoadedProgram) {
    queue().push_init_process(program);
}

/// Called by an assembly interrupt handler
/// If you have just killed the current process, you can pass NULL here
#[unsafe(no_mangle)]
pub extern "C" fn run_next_task(interrupted_processor_state: *const ProcessorState) -> ! {
    let mut q = queue();

    if !interrupted_processor_state.is_null() {
        q.current_mut().threads.current_mut().paused_state = unsafe{*interrupted_processor_state};
    }

    loop {
        let (curr_pid, curr, context) = q.advance();

        curr.memory_map.activate();

        let children = context.zombies
            .filter(|(_, proc)| proc.identity.ppid == curr_pid)
            .map(|(&pid, proc)| (pid, proc));
        let request = curr.poll2(children);
        
        match request {
            PollResult::DoNothing => {},
            PollResult::StartUserland(processor_state) => unsafe {
                drop(q);
                start_userland(&processor_state);
            },
            PollResult::RemoveZombie { pid } => {
                curr.threads.current_mut().waiting_state.take();
                q.remove_by_id(pid);
            },   
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn set_current_as_zombie(exit_code: u8) {
    queue().zombify(
        |proc| { ZombieProcess { identity: proc.identity, exit_code} }
    );
}
#[unsafe(no_mangle)]
pub extern "C" fn replace_current_process(program: LoadedProgram) {
    let mut q = queue();
    q.current_mut().replace(program);
}