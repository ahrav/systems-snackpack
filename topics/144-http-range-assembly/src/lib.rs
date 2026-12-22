//! Combine validated HTTP byte ranges for one cache key and one variant.
//! Every covered byte must agree with one strong representation identity.
//! Run `cargo run -p http-range-assembly` for a version change during a fill.
//!
//! Callers parse headers, enforce storage policy and cap object size first.
//! This exercise uses already parsed entity tags and identity-coded bytes.

/// Parsed entity tag. The string is the opaque value without quotes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag<'a> {
    /// Byte identity for this representation.
    Strong(&'a str),
    /// Semantic equivalence only.
    Weak(&'a str),
}

/// An in-progress fill, private to one selected variant.
#[derive(Debug, Default)]
pub struct Fill<'a> {
    replaced: bool,
    tag: Option<&'a str>,
    bytes: Vec<u8>,
    seen: Vec<bool>,
    covered: usize,
}

impl<'a> Fill<'a> {
    /// Supply a strong tag for the next If-Range request while incomplete.
    pub fn if_range(&self) -> Option<&'a str> {
        self.tag.filter(|_| self.covered < self.bytes.len())
    }

    /// Store a complete, validated 200 response, discarding all old ranges.
    pub fn replace(&mut self, body: &[u8]) {
        *self = Self {
            replaced: true,
            bytes: body.to_vec(),
            covered: body.len(),
            ..Self::default()
        };
    }

    /// Accept one 206 with inclusive offsets and known complete length.
    /// Reject invalid input without partially applying the fragment.
    /// On false, abandon this fill and refetch a complete representation.
    pub fn add(
        &mut self,
        tag: Tag<'a>,
        first: usize,
        last: usize,
        total: usize,
        data: &[u8],
    ) -> bool {
        let Tag::Strong(value) = tag else {
            return false;
        };
        if first > last || last >= total || data.len() != last - first + 1 {
            return false;
        }
        if let Some(old) = self.tag {
            if old != value || self.bytes.len() != total || self.covered == total {
                return false;
            }
        } else if !self.replaced {
            self.tag = Some(value);
            self.bytes.resize(total, 0);
            self.seen.resize(total, false);
        } else {
            return false;
        }
        if (first..=last)
            .zip(data)
            .any(|(i, &byte)| self.seen[i] && self.bytes[i] != byte)
        {
            return false;
        }
        for (i, &byte) in (first..=last).zip(data) {
            self.bytes[i] = byte;
            if !self.seen[i] {
                self.seen[i] = true;
                self.covered += 1;
            }
        }
        true
    }

    /// Expose a full body only when all offsets have been accounted for.
    pub fn complete(&self) -> Option<&[u8]> {
        (self.covered == self.bytes.len() && (self.tag.is_some() || self.replaced))
            .then_some(&self.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::{Fill, Tag::*};

    #[test]
    fn every_pair_of_ranges_including_duplicates_and_gaps() {
        let bytes = b"ABCDEFGH";
        for a in 0..8 {
            for b in a..8 {
                for c in 0..8 {
                    for d in c..8 {
                        let mut f = Fill::default();
                        assert!(f.add(Strong("v1"), a, b, 8, &bytes[a..=b]));
                        if f.if_range().is_some() {
                            assert!(f.add(Strong("v1"), c, d, 8, &bytes[c..=d]));
                        }
                        let union_is_full =
                            a.min(c) == 0 && b.max(d) == 7 && a.max(c) <= b.min(d) + 1;
                        assert_eq!(f.complete(), union_is_full.then_some(bytes.as_slice()));
                    }
                }
            }
        }
    }

    #[test]
    fn mismatch_and_invalid_ranges_cannot_contribute_bytes() {
        let mut f = Fill::default();
        let v = Strong("v1");
        assert!(!f.add(Weak("v1"), 0, 7, 8, b"ABCDEFGH"));
        assert!(f.add(v, 3, 7, 8, b"DEFGH"));
        assert!(!f.add(Strong("v2"), 0, 2, 8, b"123"));
        assert!(!f.add(Weak("v1"), 0, 2, 8, b"123"));
        assert!(!f.add(v, 0, 2, 9, b"123"));
        assert!(!f.add(v, 0, 2, 8, b"1"));
        assert!(!f.add(v, 2, 1, 8, b""));
        assert!(!f.add(v, 0, usize::MAX, 8, b""));
        assert!(!f.add(v, 0, 3, 8, b"1234"));
        assert_eq!(f.complete(), None);
        assert!(f.add(v, 0, 2, 8, b"ABC"));
        assert_eq!(f.complete(), Some(b"ABCDEFGH".as_slice()));
    }

    #[test]
    fn full_response_discards_old_prefix() {
        let mut f = Fill::default();
        assert!(f.add(Strong("v1"), 0, 3, 8, b"ABCD"));
        assert_eq!(f.if_range(), Some("v1"));
        f.replace(b"12345678");
        assert_eq!(f.complete(), Some(b"12345678".as_slice()));
        assert_eq!(f.if_range(), None);
        f.replace(b"");
        assert_eq!(f.complete(), Some(b"".as_slice()));
        assert!(!f.add(Strong("old"), 0, 0, 1, b"x"));
    }
}
