use super::*;

#[test]
fn known_ports_have_a_name() {
    assert_eq!(usual_service(5432), Some("postgres"));
    assert_eq!(usual_service(5433), None);
}

#[test]
fn table_is_sorted_for_the_binary_search() {
    assert!(KNOWN_PORTS.is_sorted_by(|a, b| a.0 < b.0));
}
