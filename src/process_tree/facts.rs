use std::time::Duration;

use crate::os::Pid;

pub use super::system::all_facts as all;

/// What the system knows about one process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub parent: Option<Pid>,
    pub uptime: Option<Duration>,
    pub memory_kib: u64,
    pub command: String,
}
