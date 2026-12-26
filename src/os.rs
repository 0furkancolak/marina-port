//! What the operating systems do differently: process ids, ending a process and being ended.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use self::unix::*;
#[cfg(windows)]
pub use self::windows::*;

/// Why a process could not be ended.
#[derive(Debug)]
pub enum Refusal {
    /// It has already ended.
    Gone,
    NotPermitted,
    /// The system would stop together with it.
    #[cfg(windows)]
    Critical,
    Failed(String),
}
