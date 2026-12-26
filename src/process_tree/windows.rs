//! Asks Windows about processes. The arguments of a process are never read, because they may contain
//! secrets.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use sysinfo::{Process, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use super::Parents;
use super::facts::Facts;
use crate::error::Error;
use crate::os::Pid;
use crate::text::printable;

const BYTES_PER_KIB: u64 = 1024;

/// Stands for the parent of a process whose real one has ended.
const NO_PARENT: Pid = Pid::from_raw(0);

pub fn parents() -> Result<Parents, Error> {
    let system = read(ProcessesToUpdate::All, ProcessRefreshKind::nothing());
    let pair = |process: &Process| (pid_of(process), parent_of(process, &system).unwrap_or(NO_PARENT));
    Ok(system.processes().values().map(pair).collect())
}

/// Describes every process, because the name of a parent is part of the answer, too.
pub fn all_facts(_stop: &AtomicBool) -> Result<HashMap<Pid, Facts>, Error> {
    let system = read(ProcessesToUpdate::All, ProcessRefreshKind::nothing().with_memory());
    let describe = |process: &Process| {
        let facts = Facts {
            parent: parent_of(process, &system),
            uptime: is_start_known(process).then(|| Duration::from_secs(process.run_time())),
            memory_kib: process.memory() / BYTES_PER_KIB,
            command: name_of(process),
        };
        (pid_of(process), facts)
    };
    Ok(system.processes().values().map(describe).collect())
}

pub fn names(pids: &[Pid]) -> HashMap<Pid, String> {
    let system = read(ProcessesToUpdate::Some(&to_system(pids)), ProcessRefreshKind::nothing());
    system.processes().values().map(|process| (pid_of(process), name_of(process))).collect()
}

/// Leaves out those that this program may not read.
pub fn directories(pids: &[Pid]) -> HashMap<Pid, String> {
    let details = ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always);
    let system = read(ProcessesToUpdate::Some(&to_system(pids)), details);
    let directory = |process: &Process| Some((pid_of(process), describe_directory(process.cwd()?)?));
    system.processes().values().filter_map(directory).collect()
}

/// Windows keeps a `\` at the end, which other systems do not have.
fn describe_directory(path: &Path) -> Option<String> {
    let text = path.components().as_path().to_string_lossy();
    (!text.is_empty()).then(|| printable(&text))
}

fn read(which: ProcessesToUpdate<'_>, details: ProcessRefreshKind) -> System {
    let mut system = System::new();
    system.refresh_processes_specifics(which, true, details);
    system
}

fn to_system(pids: &[Pid]) -> Vec<sysinfo::Pid> {
    pids.iter().map(|pid| sysinfo::Pid::from_u32(pid.to_system())).collect()
}

fn pid_of(process: &Process) -> Pid {
    Pid::from_system(process.pid().as_u32())
}

fn name_of(process: &Process) -> String {
    printable(&process.name().to_string_lossy())
}

/// Windows remembers the PID of the parent also after its end, when it may belong to another
/// process. Such a process has started later than the child.
fn parent_of(process: &Process, system: &System) -> Option<Pid> {
    let parent = system.process(process.parent()?)?;
    let is_other_process = is_start_known(process) && parent.start_time() > process.start_time();
    (!is_other_process).then(|| pid_of(parent))
}

fn is_start_known(process: &Process) -> bool {
    process.start_time() != 0
}
