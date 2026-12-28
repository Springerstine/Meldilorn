// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Overwrite secret bytes. This crate lists no `zeroize` dependency.
//! The wipe uses a fill and a black box, matching the memory store.

/// Overwrite `bytes` with zeros.
pub fn wipe_bytes(bytes: &mut [u8]) {
    bytes.fill(0);
    std::hint::black_box(bytes);
}

/// Overwrite a byte vector and drop its length.
pub fn wipe_vec(bytes: &mut Vec<u8>) {
    wipe_bytes(bytes);
    bytes.clear();
}
