use super::*;

#[test]
fn only_https_ports_get_an_https_address() {
    assert_eq!(local_url(3000), "http://localhost:3000/");
    assert_eq!(local_url(8443), "https://localhost:8443/");
}
