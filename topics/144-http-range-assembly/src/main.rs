//! Replay a resume request against an unchanged and a replaced object.
use http_range_assembly::{Fill, Tag::Strong};

fn main() {
    for changed in [false, true] {
        let mut fill = Fill::default();
        assert!(fill.add(Strong("v1"), 0, 3, 8, b"ABCD"));
        println!(
            "Range: bytes=4-  If-Range: \"{}\"",
            fill.if_range().unwrap()
        );
        if changed {
            fill.replace(b"12345678");
        } else {
            assert!(fill.add(Strong("v1"), 4, 7, 8, b"EFGH"));
        }
        let status = if changed { 200 } else { 206 };
        println!(
            "{status} -> {}",
            std::str::from_utf8(fill.complete().unwrap()).unwrap()
        );
    }
}
