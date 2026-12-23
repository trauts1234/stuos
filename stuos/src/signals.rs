use hashbrown::{HashMap, HashSet};
use strum::{EnumIter, FromRepr, IntoEnumIterator};
use crate::rs_uapi::syscalls::{SIGINT, SIGKILL, SIGSTOP, sigaction, sigset_t};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalDefaultAction {
    /// Terminate the process
    Term,
    /// Terminate the process (and produce a core dump)
    Dump,
    /// Re-start the process if it is stopped
    Continue,
    /// Stop the process
    Stop,
    /// Do nothing
    Nothing,
}

pub const DEFAULT_ACTIONS: [SignalDefaultAction; 32] = [
    SignalDefaultAction::Nothing,
    SignalDefaultAction::Term,
    SignalDefaultAction::Term,
    SignalDefaultAction::Dump,
    SignalDefaultAction::Dump,
    SignalDefaultAction::Dump,
    SignalDefaultAction::Dump,
    SignalDefaultAction::Dump,
    SignalDefaultAction::Dump,
    SignalDefaultAction::Term,
    SignalDefaultAction::Term,
    SignalDefaultAction::Dump,
    SignalDefaultAction::Term,
    SignalDefaultAction::Term,
    SignalDefaultAction::Term,
    SignalDefaultAction::Term,
    SignalDefaultAction::Term,
    SignalDefaultAction::Nothing,
    SignalDefaultAction::Continue,
    SignalDefaultAction::Stop,
    SignalDefaultAction::Stop,
    SignalDefaultAction::Stop,
    SignalDefaultAction::Stop,
    SignalDefaultAction::Nothing,
    SignalDefaultAction::Dump,
    SignalDefaultAction::Dump,
    SignalDefaultAction::Term,
    SignalDefaultAction::Term,
    SignalDefaultAction::Nothing,
    SignalDefaultAction::Term,
    SignalDefaultAction::Term,
    SignalDefaultAction::Dump,
];

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, EnumIter, FromRepr)]
pub enum HighSignal {
    Kill = SIGKILL,
    Stop = SIGSTOP,
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, EnumIter, FromRepr)]
pub enum LowSignal {
    Int = SIGINT
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Signal {
    Low(LowSignal),
    High(HighSignal)
}

impl Signal {
    pub const fn from_repr(discriminant: i32) -> Option<Self> {
        match (LowSignal::from_repr(discriminant), HighSignal::from_repr(discriminant)) {
            (Some(_), Some(_)) => unreachable!(),
            (Some(lo), None) => Some(Self::Low(lo)),
            (None, Some(hi)) => Some(Self::High(hi)),
            (None, None) => None
        }
    }
}

impl Signal {
    /// In case a signal causes a program to die, use this as the exit code
    pub fn make_exit_code(self) -> u8 {
        let signal_num = match self {
            Signal::Low(low_signal) => low_signal as i32,
            Signal::High(high_signal) => high_signal as i32,
        };

        (128 + signal_num).try_into().unwrap()
    }
}

#[derive(Clone, Default)]
pub struct SignalAction {
    handler: Option<unsafe extern "C" fn(i32)>,
    mask_while_handling: HashSet<LowSignal>,
}
impl SignalAction {
    pub fn new(c_sigaction: sigaction, signal_num: LowSignal) -> Self {
        assert!(c_sigaction.flags == 0);//not implemented

        let mut mask_while_handling = c_set_to_set(c_sigaction.mask);
        mask_while_handling.insert(signal_num);//block current signal if it is being handled

        Self {
            handler: c_sigaction.handler,
            mask_while_handling,
        }
    }
}
impl Into<sigaction> for SignalAction {
    fn into(self) -> sigaction {
        sigaction {
            handler: self.handler,
            mask: set_to_c_set(&self.mask_while_handling),
            flags: 0,//not implemented
        }
    }
}

#[derive(Default)]
pub struct PerProcessSignals {
    pending_high: HashSet<HighSignal>,
    pending_low: HashSet<LowSignal>,
    signal_handlers: HashMap<LowSignal, SignalAction>
}

#[derive(Default, Debug)]
pub struct PerThreadSignals {
    mask: HashSet<LowSignal>
}

impl PerProcessSignals {
    pub fn send_signal(&mut self, signal: Signal) {
        match signal {
            Signal::Low(low_signal) => self.pending_low.insert(low_signal),
            Signal::High(high_signal) => self.pending_high.insert(high_signal),
        };
    }
    pub fn set_signal_handler(&mut self, handler: SignalAction, signal: LowSignal) {
        self.signal_handlers.insert(signal, handler);
    }
    pub fn get_signal_handler(&self, signal: LowSignal) -> SignalAction {
        self.signal_handlers.get(&signal).cloned().unwrap_or_default()
    }
    
    /// Finds a high priority signal and removes it before returning the signal
    /// 
    /// Returns None if there are no high priority signals to pop
    pub fn get_next_high_priority_signal(&mut self) -> Option<HighSignal> {
        let signal = self.pending_high.iter().next().copied()?;
        self.pending_high.remove(&signal);
        Some(signal)
    }

    /// Finds a low priority signal and returns it
    ///
    /// if the signal is sent, you must remove it from the list yourself
    pub fn find_low_priority_signal(&self) -> Option<LowSignal> {
        let signal = self.pending_low.iter().next().copied()?;
        Some(signal)
    }
    pub fn remove_low_priority_signal(&mut self, signal: LowSignal) {
        assert!(self.pending_low.remove(&signal));
    }

    pub fn clone_for_fork(&self) -> Self {
        Self {
            pending_high: Default::default(),
            pending_low: Default::default(),
            signal_handlers: self.signal_handlers.clone(),
        }
    }
}

impl PerThreadSignals {
    pub fn clone_for_fork(&self) -> Self {
        Self { mask: self.mask.clone() }
    }

    pub fn to_c_mask(&self) -> sigset_t {
        self.mask.iter()
        .map(|sig| 1 << *sig as u32)
        .fold(0, |x,y| x|y)
    }

    //blocks the requested signals as well as the currently blocked signals
    pub fn block_c_mask(&mut self, to_block: sigset_t) {
        self.mask |= &c_set_to_set(to_block);
    }
    pub fn unblock_c_mask(&mut self, to_unblock: sigset_t) {
        self.mask.difference(
            &c_set_to_set(to_unblock)
        );
    }
    pub fn set_c_mask(&mut self, to_set: sigset_t) {
        self.mask = c_set_to_set(to_set);
    }
}

fn c_set_to_set(c_mask: sigset_t) -> HashSet<LowSignal> {
    LowSignal::iter()
    .filter(|&candidate| c_mask & (1 << candidate as u32) != 0)
    .collect()
}
fn set_to_c_set(mask: &HashSet<LowSignal>) -> sigset_t {
    mask.iter()
    .map(|&s| 1 << s as u32)
    .fold(0, |x,y| x|y)
}