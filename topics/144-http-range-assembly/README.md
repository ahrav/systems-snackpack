# 144. Combining partial HTTP responses

A cache stores the first four bytes of an eight-byte image. The origin
replaces the image before the cache asks for the rest. Appending the new
suffix to the old prefix would give the right length and the wrong image.

![Two ways to finish the same incomplete image](resume.svg)

## Resume a download

The first response carries `ETag: "v1"` and `Content-Range: bytes 0-3/8`.
Offsets include both endpoints. Keep the four bytes private to this cache key,
selected variant and content coding. Ask the origin for the rest.

```http
GET /image HTTP/1.1
Host: example.org
Range: bytes=4-
If-Range: "v1"
```

- **206 with the same strong tag**. Check the total, bounds and payload
  length. Reject contradictory overlaps. Expose the full body once every
  offset is present. Two copies of bytes 0–3 still cover only four bytes.
- **200 with a complete body**. Discard the old prefix. This works whether
  the image changed or the origin simply ignored Range.
- **Ambiguous 206**. Discard the fill and request a full body if the response
  lacks a matching strong tag, has a conflicting length or fails validation.
  A weak tag can describe equivalent content with different bytes.

The example assumes a well-behaved origin, parsed headers and one key with
one identity-coded variant. A strong tag alone does not select the cache key.
A real cache must enforce storage and reuse policy, update response metadata,
cap allocation before accepting the declared length and discard the fill on
failure. This example omits multipart responses and date validators.

## Run it

```sh
cargo run -p http-range-assembly
cargo test -p http-range-assembly
```

The unchanged case prints `206 -> ABCDEFGH`. The changed case prints
`200 -> 12345678`. Neither should emit `ABCD5678`. The tests check all
1,296 ordered pairs of nonempty ranges on eight bytes against an independent
interval-union rule. They also cover weak and changed tags, conflicting
overlap, invalid extents and replacement with an empty body.

## Cost

For this example, a successful resume transfers four more payload bytes.
A full replacement transfers eight. These counts exclude headers. The
implementation allocates one byte of tracking storage per object byte
in addition to the payload. Tracking intervals saves space for a few large
fragments. Refetching the full object avoids tracking altogether and can be
simpler for small objects. These are byte counts, not timing measurements.

## References

- [RFC 9110 §13.1.5](https://www.rfc-editor.org/rfc/rfc9110.html#section-13.1.5) defines If-Range and the response to a failed comparison.
- [RFC 9110 §15.3.7.3](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.3.7.3) describes combining partial responses.
- [RFC 9111 §§3.3–3.4](https://www.rfc-editor.org/rfc/rfc9111.html#section-3.3) covers incomplete cache entries and validator requirements.
