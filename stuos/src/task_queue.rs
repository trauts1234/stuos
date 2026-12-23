use alloc::collections::VecDeque;
use foldhash::fast::FixedState;
use hashbrown::HashMap;

use crate::rs_uapi::types::Pid;

//TODO should this be split into InitTask and ChildTask ??
pub trait InitTaskTemplate<Task> {
    fn spawn(self) -> Task;
}

pub trait ChildTaskTemplate<Task> {
    fn spawn_with_parent(self, parent: &Task, parent_id: Pid) -> Task;
}

//any T is a template for itself
impl<T> InitTaskTemplate<T> for T {
    fn spawn(self) -> T {
        self
    }
}

pub struct AdvanceContext<'a, Zombie> {
    pub zombies: hashbrown::hash_map::Iter<'a, i32, Zombie>
}

pub struct TaskQueue<AliveTask, Zombie> {
    alive_processes: HashMap<Pid,AliveTask, FixedState>,
    zombie_processes: HashMap<Pid, Zombie, FixedState>,
    //only contains alive processes
    order: VecDeque<Pid>,
    next_free_id: Pid
}

impl<AliveTask, Zombie> TaskQueue<AliveTask, Zombie> {
    pub const fn new() -> Self {
        Self {
            alive_processes: HashMap::with_hasher(FixedState::with_seed(69)),
            zombie_processes: HashMap::with_hasher(FixedState::with_seed(69)),
            order: VecDeque::new(),
            next_free_id: 1
        }
    }

    pub fn new_with_one(program: impl InitTaskTemplate<AliveTask>) -> Self {
        let mut ans = Self::new();
        ans.push_init_process(program);
        ans
    }

    //advances to the next process and returns a reference to it
    pub fn advance(&mut self) -> (Pid, &mut AliveTask, AdvanceContext<'_, Zombie>) {
        let old_pid = self.order.pop_front().expect("no processes in process list!");
        self.order.push_back(old_pid);

        let new_pid = self.order[0];
        (
            new_pid,
            self.alive_processes.get_mut(&new_pid).unwrap(),
            AdvanceContext {
                zombies: self.zombie_processes.iter()
            }
        )
    }

    pub fn zombies(&self) -> impl Iterator<Item = (&Pid, &Zombie)> {
        self.zombie_processes.iter()
    }

    pub fn current_pid(&self) -> Pid {
        self.order[0]
    }
    pub fn current(&self) -> &AliveTask {
        self.alive_processes.get(&self.order[0]).unwrap()
    }
    pub fn current_mut(&mut self) -> &mut AliveTask {
        self.alive_processes.get_mut(&self.order[0]).unwrap()
    }

    pub fn push_init_process(&mut self, program: impl InitTaskTemplate<AliveTask>) {
        assert!(self.order.is_empty());
        assert!(self.next_free_id == 1);

        let new_pid = self.allocate_pid();
        assert!(self.alive_processes.insert(new_pid, program.spawn()).is_none());
        self.order.push_back(new_pid);
    }

    pub fn push(&mut self, program: impl ChildTaskTemplate<AliveTask>) -> Pid {

        let parent_pid = self.order.front().unwrap();
        let new_proc = program.spawn_with_parent(self.alive_processes.get(parent_pid).unwrap(), *parent_pid);

        let new_pid = self.allocate_pid();
        assert!(self.alive_processes.insert(new_pid, new_proc).is_none());
        self.order.push_back(new_pid);
        new_pid
    }

    /// Removes a zombie
    pub fn remove_by_id(&mut self, id_to_remove: Pid) {
        self.zombie_processes.remove(&id_to_remove).unwrap();
    }

    pub fn zombify<F: FnOnce(AliveTask) -> Zombie>(&mut self, zombify_function: F) {
        let alive_pid = self.order.pop_front().unwrap();
        let alive = self.alive_processes.remove(&alive_pid).unwrap();
        assert!(self.zombie_processes.insert(alive_pid, zombify_function(alive)).is_none());
        assert!(!self.alive_processes.is_empty());
    }

    pub fn find_mut(&mut self, id: Pid) -> Option<&mut AliveTask> {
        self.alive_processes.get_mut(&id)
    }
    pub fn find_where_mut<F: Fn(&AliveTask) -> bool>(&mut self, condition: F) -> Option<&mut AliveTask> {
        self.alive_processes
        .values_mut()
        .find(|proc| condition(*proc))
    }

    fn allocate_pid(&mut self) -> Pid {
        let res = self.next_free_id;
        self.next_free_id += 1;
        res
    }
}