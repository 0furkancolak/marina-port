use nix::unistd::Pid;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::*;
use crate::error::Error;
use crate::listener::Owner;

const WIDTH: u16 = 80;

fn listener(port: u16) -> Listener {
    Listener {
        port,
        address: "127.0.0.1".to_owned(),
        owner: Owner { pid: Pid::from_raw(42), command: "node".to_owned() },
    }
}

fn new_view(port: Option<u16>) -> View {
    View::new(port, Duration::from_secs(2))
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
