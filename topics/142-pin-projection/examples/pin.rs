//! Observe a borrowed byte during completion and cancellation.
use std::future::{Future, poll_fn};
use std::task::{Context, Poll, Waker};

struct Guard<'a>(&'a u8);
impl Drop for Guard<'_> {
    fn drop(&mut self) {
        println!("drop reads {}", self.0);
    }
}

async fn read() -> u8 {
    let byte = 42;
    let guard = Guard(&byte);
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
    *guard.0
}

fn main() {
    let cx = &mut Context::from_waker(Waker::noop());
    for resume in [true, false] {
        let mut slot0 = Box::pin(Some(read()));
        let addr = std::ptr::from_ref(slot0.as_ref().as_pin_ref().unwrap().get_ref());
        assert!(slot0.as_mut().as_pin_mut().unwrap().poll(cx).is_pending());
        let mut slot1 = slot0;
        let child = slot1.as_mut().as_pin_mut().unwrap();
        assert!(std::ptr::eq(addr, child.as_ref().get_ref()));
        if resume {
            println!("{:?}", child.poll(cx));
        } else {
            println!("cancel");
        }
        slot1.set(None);
        assert!(slot1.is_none());
    }
}
