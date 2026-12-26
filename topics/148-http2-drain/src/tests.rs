use super::*;

#[test]
fn every_observation_matches_possible_application_histories() {
    // An independent witness is a subset of requests that could have run.
    // With a tight final limit, only its highest bit is fixed. Without it,
    // any subset compatible with the completed responses is possible.
    let ids = [1, 3, 5, 7, 101, NOTICE];
    let bit = |i: usize| 1_u32 << i;
    let mut traces = 0;
    for sent_to_handler in 0..64_u32 {
        let mut server = Server::default();
        // Dispatch need not follow decoding order.
        for i in [2, 5, 3, 1, 4, 0] {
            if sent_to_handler & bit(i) != 0 {
                assert!(server.reserve(ids[i]));
            }
        }
        let limit = server.freeze();
        let top = |mask: u32| (0..6).rev().find(|&i| mask & bit(i) != 0);
        assert_eq!(limit, top(sent_to_handler).map_or(0, |i| ids[i]));
        for (i, &id) in ids.iter().enumerate() {
            if sent_to_handler & bit(i) == 0 {
                assert!(!server.reserve(id));
            }
        }
        assert_eq!(server.freeze(), limit);
        for done in 0..64_u32 {
            if done & !sent_to_handler != 0 {
                continue;
            }
            for delivered in 0..=2 {
                let mut client = Client::default();
                for last in [NOTICE, limit].into_iter().take(delivered) {
                    client.receive(last);
                }
                assert_eq!(client.can_open(), delivered == 0);
                let mut possible = 0;
                for history in 0..64_u32 {
                    if done & !history == 0
                        && (delivered < 2 || top(history) == top(sent_to_handler))
                    {
                        possible |= history;
                    }
                }
                for (i, &id) in ids.iter().enumerate() {
                    let complete = done & bit(i) != 0;
                    let expected = if complete {
                        Outcome::Complete
                    } else if possible & bit(i) == 0 {
                        Outcome::Unprocessed
                    } else {
                        Outcome::Unknown
                    };
                    assert_eq!(client.at_close(id, complete), expected);
                }
                traces += 1;
            }
        }
    }
    println!("{traces} traces, {} decisions", traces * ids.len());
    assert_eq!(traces, 2187);
}

#[test]
fn direct_shutdown_and_repeated_limit() {
    let mut client = Client::default();
    client.receive(5);
    client.receive(5);
    assert!(!client.can_open());
    assert_eq!(client.at_close(3, true), Outcome::Complete);
    assert_eq!(client.at_close(5, false), Outcome::Unknown);
    assert_eq!(client.at_close(7, false), Outcome::Unprocessed);
}

#[test]
#[should_panic(expected = "limit increased")]
fn cannot_take_back_an_exclusion() {
    let mut client = Client::default();
    client.receive(0);
    client.receive(1);
}

#[test]
#[should_panic(expected = "contradicts")]
fn completed_request_must_be_covered() {
    let mut client = Client::default();
    client.receive(3);
    client.at_close(5, true);
}

#[test]
fn reject_invalid_ids() {
    for id in [0, 2, 1 << 31, u32::MAX] {
        assert!(std::panic::catch_unwind(|| Server::default().reserve(id)).is_err());
    }
}
