mod availability;
#[cfg(unix)]
mod closed_terminal;
mod completions;
mod details;
mod filters;
mod kill;
mod list;
mod query;
#[cfg(unix)]
mod screen;
mod support;
#[cfg(unix)]
mod watch;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
mod fake_programs;
