mod availability;
mod closed_terminal;
mod completions;
mod details;
mod filters;
mod kill;
mod list;
mod query;
mod screen;
mod support;
mod watch;

#[cfg(target_os = "linux")]
mod fake_programs;
