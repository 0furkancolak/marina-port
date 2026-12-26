use super::*;

fn parents(pairs: &[(i32, i32)]) -> Parents {
    pairs.iter().map(|&(pid, parent)| (Pid::from_raw(pid), Pid::from_raw(parent))).collect()
}

fn pids(numbers: &[i32]) -> Vec<Pid> {
    numbers.iter().copied().map(Pid::from_raw).collect()
}

#[test]
fn chain_goes_up_to_the_root() {
    let parents = parents(&[(1, 0), (20, 1), (30, 20), (31, 20), (40, 30)]);
    assert_eq!(ancestors(Pid::from_raw(40), &parents), pids(&[30, 20, 1, 0]));
}

#[test]
fn circle_ends() {
    let parents = parents(&[(2, 3), (3, 4), (4, 3)]);
    assert_eq!(ancestors(Pid::from_raw(2), &parents), pids(&[3, 4]));
}

#[test]
fn real_parent_is_found() {
    #[cfg(unix)]
    let parent = nix::unistd::getppid();
    #[cfg(windows)]
    let parent = facts::all(&std::sync::atomic::AtomicBool::new(false)).unwrap()[&getpid()].parent.unwrap();
    let ancestors = own_ancestors().unwrap();
    assert_eq!(ancestors.first(), Some(&parent));
    assert!(!ancestors.contains(&getpid()));
}
