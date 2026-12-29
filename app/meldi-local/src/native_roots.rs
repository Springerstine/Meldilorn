// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Native certificate roots for Windows and macOS.
//! Project crates keep `#![forbid(unsafe_code)]`.
//! Wave 0 names `rustls-native-certs` and leaves the load as a stub.
//! W-C fills the OS trust-store load. TLS stays TLS 1.3 plus X25519MLKEM768.
//! A missing store fails closed. Linux keeps the three PEM bundle paths.

use meldi_core::HostedClientError;
use rustls::RootCertStore;

/// Load the OS trust store. Wave 0 fails closed on every host.
pub fn load_native_roots() -> Result<RootCertStore, HostedClientError> {
    let _ = rustls_native_certs::load_native_certs;
    Err(HostedClientError::TlsFailed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_root_stub_fails_closed() {
        assert_eq!(
            load_native_roots().expect_err("stub"),
            HostedClientError::TlsFailed
        );
    }
}
