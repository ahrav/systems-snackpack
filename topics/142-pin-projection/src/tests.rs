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
    for step in 0..=steps {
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
        if step == steps {
            break;
        }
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
    let steps = if cfg!(miri) { 4 } else { 8 };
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
fn local_slot_completes_then_cancels_a_replacement() {
    let drops = Log::default();
    let cx = &mut Context::from_waker(Waker::noop());
    let mut slot = std::pin::pin!(Some(read(1, &drops)));
    assert_eq!(poll_slot(slot.as_mut(), cx), Some(Poll::Pending));
    assert_eq!(poll_slot(slot.as_mut(), cx), Some(Poll::Ready(1)));
    slot.set(Some(read(2, &drops)));
    assert_eq!(poll_slot(slot.as_mut(), cx), Some(Poll::Pending));
    slot.set(None);
    assert_eq!(poll_slot(slot.as_mut(), cx), None);
    assert_eq!(*drops.borrow(), [1, 2]);
}

#[test]
fn moved_handle_resumes_a_mutable_self_borrow() {
    async fn count() -> u8 {
        let mut polls = 0;
        poll_fn(|cx| {
            polls += 1;
            if polls == 1 {
                cx.waker().wake_by_ref();
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        })
        .await;
        polls
    }
    let cx = &mut Context::from_waker(Waker::noop());
    let mut slot0 = Box::pin(Some(count()));
    assert_eq!(poll_slot(slot0.as_mut(), cx), Some(Poll::Pending));
    let mut slot1 = slot0;
    assert_eq!(poll_slot(slot1.as_mut(), cx), Some(Poll::Ready(2)));
    assert!(slot1.is_none());
}

#[test]
fn unwind_drops_a_suspended_child() {
    let drops = Log::default();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut slot = Box::pin(Some(read(42, &drops)));
        let cx = &mut Context::from_waker(Waker::noop());
        assert_eq!(poll_slot(slot.as_mut(), cx), Some(Poll::Pending));
        assert!(drops.borrow().is_empty());
        panic!("cancel");
    }));
    assert_eq!(result.unwrap_err().downcast_ref::<&str>(), Some(&"cancel"));
    assert_eq!(*drops.borrow(), [42]);
}

struct Boom<'a>(&'a Log);

impl Future for Boom<'_> {
    type Output = u8;
    fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u8> {
        panic!("boom")
    }
}

impl Drop for Boom<'_> {
    fn drop(&mut self) {
        self.0.borrow_mut().push(0);
    }
}

#[test]
fn child_poll_panic_leaves_the_child_in_its_slot() {
    let drops = Log::default();
    let mut slot = Box::pin(Some(Boom(&drops)));
    let cx = &mut Context::from_waker(Waker::noop());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        poll_slot(slot.as_mut(), cx)
    }));
    assert_eq!(result.unwrap_err().downcast_ref::<&str>(), Some(&"boom"));
    assert!(slot.is_some());
    assert!(drops.borrow().is_empty());
    slot.set(None);
    assert_eq!(*drops.borrow(), [0]);
}
