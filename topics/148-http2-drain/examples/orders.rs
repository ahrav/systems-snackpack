//! Compare two connection losses using the same three order submissions.
use http2_drain::{Client, NOTICE, Server};

fn main() {
    let mut server = Server::default();
    assert!(server.reserve(3));
    assert!(server.reserve(5));
    // The transport has already received 7. It still controls dispatch.
    let mut client = Client::default();
    client.receive(NOTICE);
    assert!(!client.can_open());
    let limit = server.freeze();
    assert!(!server.reserve(7));
    for final_seen in [false, true] {
        if final_seen {
            client.receive(limit);
        }
        let outcomes = [3, 5, 7].map(|id| client.at_close(id, id == 3));
        println!("final_seen={final_seen} {outcomes:?}");
    }
}
