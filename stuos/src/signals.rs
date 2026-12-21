use core::ops::{BitOr, BitOrAssign};

use crate::rs_uapi::syscalls::{SIGKILL, SIGSTOP, sighandler_t, sigset_t};


#[repr(u32)]
#[derive(Clone, Copy, Debug)]
pub enum Signal {
    SIGKILL = SIGKILL as u32,
    SIGSTOP = SIGSTOP as u32,
}

impl Into<SignalSet> for Signal {
    fn into(self) -> SignalSet {
        SignalSet(self as u32)
    }
}
impl Into<SignalSet> for &Signal {
    fn into(self) -> SignalSet {
        (*self).into()
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct SignalSet(sigset_t);

impl BitOr for SignalSet {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for SignalSet {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
    }
}
impl BitOrAssign<Signal> for SignalSet {
    fn bitor_assign(&mut self, rhs: Signal) {
        let rhs: SignalSet = rhs.into();
        *self |= rhs;
    }
}

impl SignalSet {
    fn contains(&self, sig: Signal) -> bool {
        let sig: SignalSet = sig.into();
        !(*self | sig).is_empty()
    }
    /// returns true on success, or false if the signal wasn't set
    fn try_pop(&mut self, sig: Signal) -> bool {
        let result = self.contains(sig);
        self.0 &= !(1 << sig as u32);
        result
    }
    fn is_empty(&self) -> bool {
        self.0 == 0
    }

    fn remove_high_priority(mut self) -> Self {
        self.try_pop(Signal::SIGKILL);
        self.try_pop(Signal::SIGSTOP);
        self
    }
}

#[derive(Default)]
pub struct PerProcessSignals {
    // signal n should be delivered if 1<<n is set
    pending: SignalSet,
    signal_handlers: [Option<sighandler_t>; sigset_t::BITS as usize]
}

#[derive(Default, Debug)]
pub struct PerThreadSignals {
    // do not deliver signal n to this thread if 1<<n is set 
    mask: SignalSet
}

impl PerProcessSignals {
    pub fn send_signal(&mut self, signal: Signal) {
        self.pending |= signal;
    }
    pub fn set_signal_handler(&mut self, handler: Option<sighandler_t>, signal: Signal) {
    }
    
    /// Finds a high priority signal and removes it before returning the signal
    /// 
    /// Returns None if there are no high priority signals to pop
    pub fn get_next_high_priority_signal(&mut self) -> Option<Signal> {
        for s in [Signal::SIGSTOP, Signal::SIGKILL] {
            if self.pending.contains(s) {
                self.pending.try_pop(s);
                return Some(s);
            }
        }

        None
    }

    pub fn clone_for_fork(&self) -> Self {
        Self {
            pending: Default::default(),
            signal_handlers: self.signal_handlers.clone(),
        }
    }
}

impl PerThreadSignals {
    pub fn set_mask(&mut self, mask: SignalSet) {
        self.mask = mask.remove_high_priority();
    }
    pub fn get_mask(&self) -> SignalSet {
        self.mask
    }
    pub fn clone_for_fork(&self) -> Self {
        Self { mask: self.mask }
    }
}