//! Poll a child inline without moving it out of its pinned slot.
//! Run the two exit paths with `cargo run -p pin-projection --example pin`.
#![forbid(unsafe_code)]

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

/// Poll once. Leave a pending child in place and clear a finished child
/// before returning its output. An empty slot returns `None`.
///
/// A caller can cancel with `slot.set(None)` at any suspension point.
///
/// ```
/// use pin_projection::poll_slot;
/// use std::task::{Context, Poll, Waker};
/// let mut slot = std::pin::pin!(Some(async { 42 }));
/// let cx = &mut Context::from_waker(Waker::noop());
/// assert_eq!(poll_slot(slot.as_mut(), cx), Some(Poll::Ready(42)));
/// assert_eq!(poll_slot(slot.as_mut(), cx), None);
/// ```
///
/// Extracting the inline future would require a movement guarantee.
///
/// ```compile_fail,E0277
/// let mut slot = Box::pin(Some(async { 42 }));
/// let _moved = slot.as_mut().get_mut().take();
/// ```
///
/// An outer option can instead own a movable handle.
///
/// ```
/// let mut slot = Some(Box::pin(async { 42 }));
/// let _handle = slot.take().unwrap();
/// assert!(slot.is_none());
/// ```
pub fn poll_slot<F: Future>(
    mut slot: Pin<&mut Option<F>>,
    cx: &mut Context<'_>,
) -> Option<Poll<F::Output>> {
    let result = slot.as_mut().as_pin_mut()?.poll(cx);
    if result.is_ready() {
        slot.set(None);
    }
    Some(result)
}

#[cfg(test)]
mod tests;
