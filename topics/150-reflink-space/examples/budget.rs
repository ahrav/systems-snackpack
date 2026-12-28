//! Exercise the six-block limit across two generations.
use reflink_space::Store;

fn main() {
    let mut file = Store::new(*b"ABCD", 6);
    file.snapshot();
    assert!(file.write(1, b'x'));
    assert!(file.write(1, b'X'));
    file.snapshot();
    println!(
        "after S1: used={} need={} free={}",
        file.used(),
        file.needed(1..3),
        6 - file.used()
    );
    assert!(!file.unshare(1..3));
    assert!(file.write(1, b'Y'));
    assert!(!file.write(2, b'Z'));
    println!("write C refused at {}/6", file.used());
    file.expire(0);
    assert!(file.write(2, b'Z'));
    println!(
        "S1={} live={} used={}/6",
        std::str::from_utf8(&file.saved(0)).unwrap(),
        std::str::from_utf8(&file.live()).unwrap(),
        file.used()
    );
}
