//! Where the system tools are.
//!
//! macOS always uses the copies that ship with it, so other programs in `PATH` cannot take their
//! place. Linux distributions disagree on the directories, so there `PATH` decides.

#[cfg(target_os = "macos")]
pub const LSOF: &str = "/usr/sbin/lsof";
#[cfg(target_os = "macos")]
pub const PS: &str = "/bin/ps";
#[cfg(target_os = "macos")]
pub const BROWSER_OPENER: &str = "/usr/bin/open";

#[cfg(not(target_os = "macos"))]
pub const LSOF: &str = "lsof";
#[cfg(not(target_os = "macos"))]
pub const PS: &str = "ps";
#[cfg(not(target_os = "macos"))]
pub const BROWSER_OPENER: &str = "xdg-open";
