//! Poll a child inline without moving it out of its pinned slot.
//!
//! A pinned child stays at one address until its destructor returns. The slot
//! drops it there, on completion or cancellation, before it stores another
//! value.
//!
//! Run the two exit paths with `cargo run -p pin-projection --example pin`.
//! That example drives `Option::as_pin_mut` and `Pin::set` directly.
//! [`poll_slot`] packages the projection and the clear after completion.
#![forbid(unsafe_code)]

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

/// Poll once. Leave a pending child in place and clear a finished child
/// before returning its output. An empty slot returns `None`.
///
/// A caller can cancel with `slot.set(None)` at any suspension point.
/// A panic in the child's `poll` propagates and leaves the child in the slot.
/// A caller that catches the panic clears the slot with `slot.set(None)` or
/// drops the slot.
///
/// ```
/// use pin_projection::poll_slot;
/// use std::task::{Context, Poll, Waker};
/// let cx = &mut Context::from_waker(Waker::noop());
/// let mut slot = std::pin::pin!(Some(async { 42 }));
/// assert_eq!(poll_slot(slot.as_mut(), cx), Some(Poll::Ready(42)));
/// assert_eq!(poll_slot(slot.as_mut(), cx), None);
///
/// let mut idle = std::pin::pin!(Some(std::future::pending::<u8>()));
/// assert_eq!(poll_slot(idle.as_mut(), cx), Some(Poll::Pending));
/// assert!(idle.is_some());
/// idle.set(None);
/// assert_eq!(poll_slot(idle.as_mut(), cx), None);
/// ```
///
/// Extracting the inline future requires `Unpin`.
///
/// ```compile_fail,E0277
/// let mut slot = Box::pin(Some(async { 42 }));
/// let _moved = slot.as_mut().get_mut().take();
/// ```
///
/// An outer option can instead own a movable handle. The handle changes
/// owners while the suspended child stays at its heap address.
///
/// ```
/// use std::future::pending;
/// use std::task::{Context, Waker};
/// let cx = &mut Context::from_waker(Waker::noop());
/// let mut slot = Some(Box::pin(async { pending::<u8>().await }));
/// assert!(slot.as_mut().unwrap().as_mut().poll(cx).is_pending());
/// let mut handle = slot.take().unwrap();
/// assert!(slot.is_none());
/// assert!(handle.as_mut().poll(cx).is_pending());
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
