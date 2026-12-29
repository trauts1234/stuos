use crate::syscalls::{rlim_t, rlimit};

impl Default for rlimit {
    fn default() -> Self {
        Self {
            rlim_cur: rlim_t::MAX,
            rlim_max: rlim_t::MAX,
        }
    }
}