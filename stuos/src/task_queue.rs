use alloc::collections::VecDeque;
use foldhash::fast::FixedState;
use hashbrown::HashMap;

use crate::rs_uapi::types::Pid;

pub trait TaskTemplate<Task> {
    fn spawn_with_parent(self, parent: &Task, parent_id: Pid) -> Task;
    fn spawn(self) -> Task;
}

pub struct TaskQueue<Task> 
{
    processes: HashMap<Pid,Task, FixedState>,
    order: VecDeque<Pid>,
    next_free_id: Pid
}

impl<Task> TaskQueue<Task> {
    pub const fn new() -> Self {
        Self {
            processes: HashMap::with_hasher(FixedState::with_seed(69)),
            order: VecDeque::new(),
            next_free_id: 1
        }
    }

    pub fn current_pid(&self) -> Pid {
        self.order[0]
    }
    pub fn current(&self) -> &Task {
        self.processes.get(&self.order[0]).unwrap()
    }
    pub fn current_mut(&mut self) -> &mut Task {
        self.processes.get_mut(&self.order[0]).unwrap()
    }

    pub fn push(&mut self, program: impl TaskTemplate<Task>) -> Pid {

        let new_proc = match self.order.front() {
            Some(parent_pid) => program.spawn_with_parent(self.processes.get(parent_pid).unwrap(), *parent_pid),
            None => program.spawn()
        };

        let new_pid = self.allocate_pid();
        assert!(self.processes.insert(new_pid, new_proc).is_none());
        self.order.push_back(new_pid);
        new_pid
    }

    fn allocate_pid(&mut self) -> Pid {
        let res = self.next_free_id;
        self.next_free_id += 1;
        res
    }
}