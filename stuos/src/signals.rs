use core::ffi::c_int;

use hashbrown::{HashMap, HashSet};

use crate::rs_uapi::syscalls::{SIGINT, SIGKILL, SIGSTOP, sighandler_t};


#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HighSignal {
    Kill = SIGKILL,
    Stop = SIGSTOP,
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LowSignal {
    Int = SIGINT
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Signal {
    Low(LowSignal),
    High(HighSignal)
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

#[derive(Default)]
pub struct PerProcessSignals {
    pending_high: HashSet<HighSignal>,
    pending_low: HashSet<LowSignal>,
    signal_handlers: HashMap<LowSignal, unsafe extern "C" fn(c_int)>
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
    pub fn set_signal_handler(&mut self, handler: sighandler_t, signal: LowSignal) {
        if let Some(h) = handler {
            self.signal_handlers.insert(signal, h);
        } else {
            self.signal_handlers.remove(&signal);
        }
    }
    
    /// Finds a high priority signal and removes it before returning the signal
    /// 
    /// Returns None if there are no high priority signals to pop
    pub fn get_next_high_priority_signal(&mut self) -> Option<HighSignal> {
        let signal = self.pending_high.iter().next().copied()?;
        self.pending_high.remove(&signal);
        Some(signal)
    }

    pub fn get_next_low_priority_signal(&mut self) -> Option<LowSignal> {
        let signal = self.pending_low.iter().next().copied()?;
        self.pending_low.remove(&signal);
        Some(signal)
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
}