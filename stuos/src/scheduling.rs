use crate::{processes::{AliveProcess, LoadedProgram, PollResult, ZombieProcess}, task_queue::TaskQueue, threads::{ProcessorState, ThreadState}};
use spin::{Mutex, MutexGuard};

unsafe extern "C" {
    fn start_userland(processor_state: *const ProcessorState) -> !;
}

//the front element is the currently running process
static PROCESSES_QUEUE: Mutex<TaskQueue<AliveProcess, ZombieProcess>> = Mutex::new(TaskQueue::new());

pub fn queue<'a>() -> MutexGuard<'a, TaskQueue<AliveProcess, ZombieProcess>>{
    PROCESSES_QUEUE.try_lock().unwrap()
}

pub fn set_init_process(program: LoadedProgram) {
    queue().push_init_process(program);
}

/// Called by an assembly interrupt handler
/// If you can't update the current thread's state (e.g you've just killed the thread), you can pass NULL here
#[unsafe(no_mangle)]
pub extern "C" fn run_next_task(interrupted_processor_state: *const ProcessorState) -> ! {
    let mut q = queue();

    if !interrupted_processor_state.is_null() {
        q.current_mut().threads.current_mut().current_context_mut().processor_state = unsafe{*interrupted_processor_state};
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
                curr.threads.current_mut().thread_state = ThreadState::RunningNormally;
                q.remove_by_id(pid);
            },
            PollResult::ZombifyMyself { exit_code } => {
                q.zombify(
                    |proc| ZombieProcess { identity: proc.identity, exit_code }
                );
            },
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn replace_current_process(program: LoadedProgram) {
    let mut q = queue();
    q.current_mut().replace(program);
}