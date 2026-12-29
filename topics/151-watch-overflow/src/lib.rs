//! Invalidate a whole directory-name cache on an observed change or loss.
//!
//! A single owner serializes event handling and publication. It installs all
//! watches before scanning and drains available events before calling finish.
//! Run `cargo run -p watch-overflow --example schedules` for the history check.
//!
//! ```
//! use watch_overflow::Cache;
//! let mut cache = Cache::default();
//! let scan = cache.begin();
//! cache.invalidate(); // A create arrived while the worker listed the directory.
//! assert!(!cache.finish(scan, Some(vec!["blue"])));
//! assert_eq!(cache.read(), None);
//! ```

use std::sync::Arc;

/// One private scan's identity. The worker returns this token with its result.
pub struct Scan(Arc<()>);

/// All cached answers that depend on a single notification queue.
pub struct Cache<T> {
    visible: Option<T>,
    active: Option<Arc<()>>,
}

impl<T> Default for Cache<T> {
    fn default() -> Self {
        Self {
            visible: None,
            active: None,
        }
    }
}

impl<T> Cache<T> {
    /// Return None for bypass. A published empty collection proves a cached miss.
    pub fn read(&self) -> Option<&T> {
        self.visible.as_ref()
    }

    /// Process a change, overflow, watch loss or local delivery failure.
    pub fn invalidate(&mut self) {
        self.visible = None;
        self.active = None;
    }

    /// Start a replacement after installing watches. Supersede any earlier scan.
    pub fn begin(&mut self) -> Scan {
        self.invalidate();
        // A late worker keeps its allocation alive, so identity cannot be reused.
        let token = Arc::new(());
        self.active = Some(Arc::clone(&token));
        Scan(token)
    }

    /// Publish a complete listing only while this scan is current.
    /// Pass None for any coverage or enumeration error.
    pub fn finish(&mut self, scan: Scan, listing: Option<T>) -> bool {
        if !self
            .active
            .as_ref()
            .is_some_and(|id| Arc::ptr_eq(id, &scan.0))
        {
            return false;
        }
        self.active = None;
        self.visible = listing;
        self.visible.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_revokes_hits_and_misses() {
        let mut cache = Cache::default();
        let first = cache.begin();
        assert!(cache.finish(first, Some(["live/blue"])));
        assert!(!cache.read().unwrap().contains(&"live/green"));
        cache.invalidate();
        assert_eq!(cache.read(), None);
        let retry = cache.begin();
        cache.invalidate();
        assert!(!cache.finish(retry, Some(["live/blue"])));
        assert_eq!(cache.read(), None);
    }

    #[test]
    fn late_worker_cannot_displace_a_newer_scan_or_its_result() {
        let mut cache = Cache::default();
        let first = cache.begin();
        let second = cache.begin();
        let third = cache.begin();
        assert!(!cache.finish(first, Some(1)));
        assert!(cache.finish(third, Some(3)));
        assert!(!cache.finish(second, Some(2)));
        assert_eq!(cache.read(), Some(&3));
    }

    #[test]
    fn independent_instances_and_partial_reads() {
        let mut a = Cache::<u8>::default();
        let mut b = Cache::default();
        let left = a.begin();
        let right = b.begin();
        assert!(!b.finish(left, Some(1)));
        assert!(b.finish(right, Some(0)));
        a.invalidate();
        let retry = a.begin();
        assert!(!a.finish(retry, None));
        assert_eq!(a.read(), None);
        assert_eq!(b.read(), Some(&0));
    }
}
