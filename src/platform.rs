/// The copy that ships with macOS, so a different `lsof` in `PATH` cannot take its place.
#[cfg(target_os = "macos")]
pub const LSOF: &str = "/usr/sbin/lsof";

/// Linux distributions disagree on the directory, so `PATH` decides.
#[cfg(not(target_os = "macos"))]
pub const LSOF: &str = "lsof";
