use super::*;
use std::cell::RefCell;
use std::future::poll_fn;
use std::task::Waker;

type Log = RefCell<Vec<u8>>;

struct Guard<'a> {
    byte: &'a u8,
    drops: &'a Log,
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        self.drops.borrow_mut().push(*self.byte);
    }
}

async fn read(id: u8, drops: &Log) -> u8 {
    let byte = id;
    let guard = Guard { byte: &byte, drops };
    let mut first = true;
    poll_fn(move |cx| {
        if std::mem::take(&mut first) {
            cx.waker().wake_by_ref();
            Poll::Pending
        } else {
            Poll::Ready(())
        }
    })
    .await;
    *guard.byte
}

#[derive(Clone, Copy)]
enum State {
    Fresh(u8),
    Waiting(u8),
    Empty,
}

fn history(mut code: usize, steps: u32) {
    use State::*;
    let drops = Log::default();
    let mut slots = [1, 2].map(|id| Box::pin(Some(read(id, &drops))));
    let mut seen = vec![None; steps as usize + 3];
    let cx = &mut Context::from_waker(Waker::noop());
    // The oracle uses only logical IDs and event order.
    let mut model = [Fresh(1), Fresh(2)];
    let mut expected = Vec::new();
    for step in 0..steps {
        let op = code % 4;
        code /= 4;
        match op {
            0 => {
                let result = match model[0] {
                    Fresh(id) => {
                        model[0] = Waiting(id);
                        Some(Poll::Pending)
                    }
                    Waiting(id) => {
                        model[0] = Empty;
                        expected.push(id);
                        Some(Poll::Ready(id))
                    }
                    Empty => None,
                };
                assert_eq!(poll_slot(slots[0].as_mut(), cx), result);
            }
            1 => {
                slots.swap(0, 1);
                model.swap(0, 1);
            }
            2 | 3 => {
                if let Waiting(id) = model[0] {
                    expected.push(id);
                }
                let next = (op == 3).then_some(step as u8 + 3);
                slots[0].set(next.map(|id| read(id, &drops)));
                model[0] = next.map_or(Empty, Fresh);
            }
            _ => unreachable!(),
        }
        for (slot, state) in slots.iter().zip(model) {
            match state {
                Empty => assert!(slot.is_none()),
                Fresh(id) | Waiting(id) => {
                    let addr = std::ptr::from_ref(slot.as_ref().as_pin_ref().unwrap().get_ref());
                    assert_eq!(*seen[id as usize].get_or_insert(addr), addr);
                }
            }
        }
        assert_eq!(*drops.borrow(), expected);
    }
    for (slot, state) in slots.into_iter().zip(model) {
        if let Waiting(id) = state {
            expected.push(id);
        }
        drop(slot);
        assert_eq!(*drops.borrow(), expected);
    }
}

#[test]
fn all_schedules() {
    let steps = if cfg!(miri) { 3 } else { 8 };
    for code in 0..4usize.pow(steps) {
        history(code, steps);
    }
    println!("{} histories of {steps} operations", 4usize.pow(steps));
}

#[test]
fn cancellation_before_first_poll_never_constructs_a_guard() {
    let drops = Log::default();
    let mut slot = std::pin::pin!(Some(read(42, &drops)));
    slot.set(None);
    assert!(drops.borrow().is_empty());
}

#[test]
fn unwind_drops_a_suspended_child() {
    let drops = Log::default();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut slot = Box::pin(Some(read(42, &drops)));
        let cx = &mut Context::from_waker(Waker::noop());
        assert_eq!(poll_slot(slot.as_mut(), cx), Some(Poll::Pending));
        panic!("cancel");
    }));
    assert!(result.is_err());
    assert_eq!(*drops.borrow(), [42]);
}
