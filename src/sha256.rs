//! Stable SHA-256 content keys for reference frames and eval sidecars.

use std::fmt::Write as _;

pub(crate) fn digest_hex(digest: ring::digest::Digest) -> String {
    let mut out = String::with_capacity(64);
    for byte in digest.as_ref() {
        write!(out, "{byte:02x}").expect("writing to a String cannot fail");
    }
    out
}

/// The lowercase 64-hex SHA-256 of a byte string.
pub fn sha256_hex(bytes: &[u8]) -> String {
    digest_hex(ring::digest::digest(&ring::digest::SHA256, bytes))
}
