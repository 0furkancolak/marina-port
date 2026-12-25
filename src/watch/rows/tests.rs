use nix::unistd::Pid;

use super::*;
use crate::listener::Owner;

fn listener(port: u16, pid: i32, command: &str) -> Listener {
    Listener {
        port,
        address: "127.0.0.1".to_owned(),
        owner: Owner { pid: Pid::from_raw(pid), command: command.to_owned() },
        user: Some("ayse".to_owned()),
        directory: Some("/srv/shop".to_owned()),
    }
}

fn wide() -> Columns {
    let mut columns = Columns::basic();
    columns.add_wide();
    columns
}

fn three_rows(columns: Columns) -> Rows {
    let mut rows = Rows::new(columns);
    rows.replace(vec![
        listener(3000, 10, "node"),
        listener(4000, 20, "Postgres"),
        listener(5000, 30, "node"),
    ]);
    rows
}

fn matching_ports(rows: &Rows) -> Vec<u16> {
    rows.matching().iter().map(|listener| listener.port).collect()
}

#[test]
fn filter_searches_every_shown_column_ignoring_case() {
    for (filter, expected) in [
        ("", vec![3000, 4000, 5000]),
        ("NODE", vec![3000, 5000]),
        ("postgres", vec![4000]),
        ("500", vec![5000]),
        ("20", vec![4000]),
        ("nothing", vec![]),
    ] {
        let mut rows = three_rows(Columns::basic());
        rows.set_filter(filter.to_owned());
        assert_eq!(matching_ports(&rows), expected, "{filter:?}");
    }
}

#[test]
fn hidden_columns_are_not_searched() {
    for (columns, expected) in [(Columns::basic(), 0), (wide(), 3)] {
        let mut rows = three_rows(columns);
        rows.set_filter("shop".to_owned());
        assert_eq!(rows.matching().len(), expected);
    }
}

#[test]
fn selection_follows_its_process_when_rows_move() {
    let mut rows = three_rows(Columns::basic());
    rows.navigate(KeyCode::Down);
    rows.navigate(KeyCode::Down);
    assert_eq!(rows.selected().unwrap().port, 4000);

    rows.replace(vec![listener(80, 5, "nginx"), listener(3000, 10, "node"), listener(4000, 20, "Postgres")]);
    assert_eq!(rows.selected().unwrap().port, 4000);
    rows.set_filter("postgres".to_owned());
    assert_eq!(rows.selected().unwrap().port, 4000);
    rows.set_filter(String::new());
    assert_eq!(rows.selected().unwrap().port, 4000);
}

#[test]
fn nothing_is_selected_in_an_empty_or_untouched_list() {
    let mut rows = three_rows(Columns::basic());
    assert_eq!(rows.selected(), None);
    rows.navigate(KeyCode::End);
    assert_eq!(rows.selected().unwrap().port, 5000);
    rows.set_filter("nothing".to_owned());
    assert_eq!(rows.selected(), None);
    assert!(rows.are_all_hidden());
}

#[test]
fn rows_are_sorted_by_the_chosen_column() {
    let mut rows = three_rows(Columns::basic());
    rows.replace(vec![listener(3000, 200, "node"), listener(4000, 30, "Apache"), listener(5000, 100, "zsh")]);
    rows.navigate(KeyCode::Down);
    for (expected_order, expected_ports) in [
        (Some("by PID"), [4000, 5000, 3000]),
        (Some("by PROCESS"), [4000, 3000, 5000]),
        (Some("by ADDRESS"), [3000, 4000, 5000]),
        (None, [3000, 4000, 5000]),
    ] {
        rows.sort_by_next_column();
        assert_eq!(rows.describe_order().as_deref(), expected_order);
        assert_eq!(matching_ports(&rows), expected_ports);
        assert_eq!(rows.selected().unwrap().port, 3000);
    }
    rows.reverse();
    assert_eq!(rows.describe_order().as_deref(), Some("by PORT reversed"));
    assert_eq!(matching_ports(&rows), [5000, 4000, 3000]);
}

#[test]
fn only_later_scans_bring_news() {
    let mut rows = three_rows(Columns::basic());
    let now = Instant::now();
    assert!(!rows.changes().is_new(&listener(3000, 10, "node"), now));
    rows.replace(vec![listener(3000, 10, "node"), listener(80, 5, "nginx")]);
    assert!(rows.changes().is_new(&listener(80, 5, "nginx"), Instant::now()));
    rows.clear();
    rows.replace(vec![listener(443, 5, "nginx")]);
    assert!(!rows.changes().is_new(&listener(443, 5, "nginx"), Instant::now()));
}
