use nix::unistd::Pid;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::*;
use crate::error::Error;
use crate::listener::{Owner, Protocol};
use crate::ports::Ports;

const WIDTH: u16 = 80;

fn listener(port: u16) -> Listener {
    Listener {
        port,
        address: "127.0.0.1".to_owned(),
        owner: Owner { pid: Pid::from_raw(42), command: "node".to_owned() },
        user: None,
        directory: None,
    }
}

fn new_view(port: Option<u16>) -> View {
    let query = Query { ports: port.map(Ports::single), ..Query::all(Protocol::Tcp) };
    View::new(query, Columns::basic(), Duration::from_secs(2))
}

fn screen(view: &mut View, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(WIDTH, height)).unwrap();
    terminal.draw(|frame| view.draw(frame)).unwrap();
    terminal.backend().to_string()
}

#[test]
fn shows_scanning_before_the_first_result() {
    let screen = screen(&mut new_view(None), 8);
    assert!(screen.contains("scanning..."), "{screen}");
    assert!(!screen.contains("No visible process"), "{screen}");
}

#[test]
fn shows_the_listeners() {
    let mut view = new_view(None);
    view.update(Ok(vec![listener(3000)]));
    let screen = screen(&mut view, 8);
    assert!(screen.contains("3000  42   node     127.0.0.1"), "{screen}");
    assert!(screen.contains("updated 0 s ago"), "{screen}");
}

#[test]
fn failed_scan_keeps_the_old_list_and_shows_the_error() {
    let mut view = new_view(None);
    view.update(Ok(vec![listener(3000)]));
    view.update(Err(Error::LsofFailed("broken".to_owned())));
    let screen = screen(&mut view, 8);
    assert!(screen.contains("3000"), "{screen}");
    assert!(screen.contains("lsof failed: broken (list updated"), "{screen}");
}

#[test]
fn closed_port_disappears() {
    let mut view = new_view(Some(3000));
    view.update(Ok(vec![listener(3000)]));
    view.update(Ok(Vec::new()));
    let screen = screen(&mut view, 8);
    assert!(screen.contains("No visible process listens on TCP port 3000."), "{screen}");
}

#[test]
fn long_list_scrolls_with_the_selection() {
    let mut view = new_view(None);
    view.update(Ok((3000..3020).map(listener).collect()));
    for _ in 0..15 {
        view.handle_key(KeyCode::Down);
    }
    let screen = screen(&mut view, 8);
    assert!(screen.contains("3014"), "{screen}");
    assert!(!screen.contains("3000"), "{screen}");
}

/// Eight lines leave room for four listeners.
const SHORT_SCREEN: u16 = 8;

fn view_of_twenty() -> View {
    let mut view = new_view(None);
    view.update(Ok((3000..3020).map(listener).collect()));
    view
}

fn screen_after(view: &mut View, key: KeyCode) -> String {
    view.handle_key(key);
    screen(view, SHORT_SCREEN)
}

#[test]
fn hidden_rows_are_announced() {
    let mut view = view_of_twenty();
    let short = screen(&mut view, SHORT_SCREEN);
    assert!(short.contains("rows 1-4 of 20, updated 0 s ago"), "{short}");

    let tall = screen(&mut view, 30);
    assert!(!tall.contains("rows"), "{tall}");
}

#[test]
fn hidden_rows_are_announced_next_to_an_error() {
    let mut view = view_of_twenty();
    view.update(Err(Error::LsofFailed("broken".to_owned())));
    let screen = screen(&mut view, SHORT_SCREEN);
    assert!(screen.contains("rows 1-4 of 20, lsof failed: broken"), "{screen}");
}

#[test]
fn home_and_end_jump_to_the_edges() {
    let mut view = view_of_twenty();
    let end = screen_after(&mut view, KeyCode::End);
    assert!(end.contains("3019") && end.contains("rows 17-20 of 20"), "{end}");

    let home = screen_after(&mut view, KeyCode::Home);
    assert!(home.contains("3000") && home.contains("rows 1-4 of 20"), "{home}");
}

#[test]
fn page_keys_move_by_one_screen() {
    let mut view = view_of_twenty();
    screen_after(&mut view, KeyCode::Home);
    screen_after(&mut view, KeyCode::PageDown);
    assert_eq!(view.rows.table_state.selected(), Some(4));
    screen_after(&mut view, KeyCode::PageDown);
    assert_eq!(view.rows.table_state.selected(), Some(8));
    screen_after(&mut view, KeyCode::PageUp);
    assert_eq!(view.rows.table_state.selected(), Some(4));
}

#[test]
fn page_keys_stop_at_the_edges() {
    let mut view = view_of_twenty();
    for _ in 0..10 {
        screen_after(&mut view, KeyCode::PageDown);
    }
    assert_eq!(view.rows.table_state.selected(), Some(19));
    for _ in 0..10 {
        screen_after(&mut view, KeyCode::PageUp);
    }
    assert_eq!(view.rows.table_state.selected(), Some(0));
}

#[test]
fn shrinking_list_keeps_the_range_valid() {
    let mut view = view_of_twenty();
    screen_after(&mut view, KeyCode::End);
    view.update(Ok((3000..3006).map(listener).collect()));
    let screen = screen(&mut view, SHORT_SCREEN);
    assert!(screen.contains("rows 3-6 of 6") && screen.contains("3005"), "{screen}");
}

#[test]
fn screen_without_room_for_rows_does_not_crash() {
    let mut view = view_of_twenty();
    for height in 1..=4 {
        screen(&mut view, height);
        view.handle_key(KeyCode::PageDown);
    }
}

#[test]
fn page_keys_move_the_view_by_a_full_screen() {
    let mut view = view_of_twenty();
    screen(&mut view, SHORT_SCREEN);
    for (key, expected) in [
        (KeyCode::PageDown, "rows 5-8 of 20"),
        (KeyCode::PageDown, "rows 9-12 of 20"),
        (KeyCode::PageUp, "rows 5-8 of 20"),
        (KeyCode::Home, "rows 1-4 of 20"),
        (KeyCode::PageDown, "rows 5-8 of 20"),
        (KeyCode::End, "rows 17-20 of 20"),
        (KeyCode::PageDown, "rows 17-20 of 20"),
        (KeyCode::PageUp, "rows 13-16 of 20"),
    ] {
        let screen = screen_after(&mut view, key);
        assert!(screen.contains(expected), "{key:?} should show {expected}: {screen}");
    }
}

#[test]
fn incomplete_pages_stop_at_the_edges() {
    let mut view = view_of_twenty();
    view.update(Ok((3000..3006).map(listener).collect()));
    screen(&mut view, SHORT_SCREEN);
    let down = screen_after(&mut view, KeyCode::PageDown);
    assert!(down.contains("rows 3-6 of 6"), "{down}");
    let up = screen_after(&mut view, KeyCode::PageUp);
    assert!(up.contains("rows 1-4 of 6"), "{up}");
}

#[test]
fn quit_key_stays_visible_on_a_narrow_screen() {
    let mut terminal = Terminal::new(TestBackend::new(20, SHORT_SCREEN)).unwrap();
    terminal.draw(|frame| view_of_twenty().draw(frame)).unwrap();
    let screen = terminal.backend().to_string();
    assert!(screen.contains("q: quit"), "{screen}");
}

fn type_text(view: &mut View, text: &str) {
    for c in text.chars() {
        assert_eq!(view.handle_key(KeyCode::Char(c)), Action::None);
    }
}

fn view_with_selection() -> View {
    let mut view = view_of_twenty();
    view.handle_key(KeyCode::Down);
    view
}

#[test]
fn closing_needs_a_selected_row() {
    let mut view = view_of_twenty();
    let screen = screen_after(&mut view, KeyCode::Char('x'));
    assert!(screen.contains("Select a row"), "{screen}");
    assert_eq!(view.handle_key(KeyCode::Char('y')), Action::None);
}

#[test]
fn only_y_confirms_the_close() {
    let mut view = view_with_selection();
    let question = screen_after(&mut view, KeyCode::Char('x'));
    assert!(question.contains("Send SIGTERM to node (PID 42), port 3000?"), "{question}");
    assert_eq!(view.handle_key(KeyCode::Char('y')), Action::Close(listener(3000)));

    for key in [KeyCode::Enter, KeyCode::Esc, KeyCode::Char('q'), KeyCode::Char('x'), KeyCode::Down] {
        view.handle_key(KeyCode::Char('x'));
        assert_eq!(view.handle_key(key), Action::None, "{key:?}");
        assert_eq!(view.handle_key(KeyCode::Char('y')), Action::None, "{key:?}");
    }
}

#[test]
fn question_keeps_its_target_when_the_list_changes() {
    let mut view = view_with_selection();
    view.handle_key(KeyCode::Char('x'));
    view.update(Ok(vec![listener(4000)]));
    assert_eq!(view.handle_key(KeyCode::Char('y')), Action::Close(listener(3000)));
}

#[test]
fn letters_typed_into_the_filter_are_not_commands() {
    let mut view = view_with_selection();
    view.handle_key(KeyCode::Char('/'));
    type_text(&mut view, "qxy/");
    let typing = screen(&mut view, SHORT_SCREEN);
    assert!(typing.contains("Filter: qxy/_") && typing.contains("No row matches"), "{typing}");

    for _ in 0..4 {
        view.handle_key(KeyCode::Backspace);
    }
    type_text(&mut view, "3007");
    let filtered = screen_after(&mut view, KeyCode::Enter);
    assert!(filtered.contains("filter \"3007\"") && !filtered.contains("3001"), "{filtered}");
}

#[test]
fn escape_clears_the_filter_before_it_quits() {
    let mut view = view_of_twenty();
    view.handle_key(KeyCode::Char('/'));
    type_text(&mut view, "3007");
    view.handle_key(KeyCode::Enter);
    assert_eq!(view.handle_key(KeyCode::Esc), Action::None);
    assert!(screen(&mut view, SHORT_SCREEN).contains("3000"));
    assert_eq!(view.handle_key(KeyCode::Esc), Action::Quit);
}

#[test]
fn filter_length_is_limited() {
    let mut view = view_of_twenty();
    view.handle_key(KeyCode::Char('/'));
    type_text(&mut view, &"a".repeat(MAX_FILTER_CHARS + 5));
    assert_eq!(view.rows.filter().len(), MAX_FILTER_CHARS);
}

#[test]
fn close_result_stays_until_the_next_key() {
    let mut view = view_of_twenty();
    view.show_close_result(Err(Error::OwnerChanged(3000)));
    assert!(screen(&mut view, SHORT_SCREEN).contains("no signal was sent"));
    assert!(!screen_after(&mut view, KeyCode::Down).contains("no signal was sent"));
}
