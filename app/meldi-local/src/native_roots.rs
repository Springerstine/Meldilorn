// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Native certificate roots for Windows and macOS.
//! Project crates keep `#![forbid(unsafe_code)]`.
//! `rustls-native-certs` 0.8.5 loads the OS trust store.
//! The loader crate may use unsafe inside that crate.
//! WHEN no roots load THE SYSTEM SHALL fail closed.
//! Linux hosted TLS keeps the three PEM bundle paths.

use meldi_core::HostedClientError;
use rustls::pki_types::CertificateDer;
use rustls::RootCertStore;

/// Load the OS trust store through `rustls-native-certs`.
/// An empty store fails closed.
pub fn load_native_roots() -> Result<RootCertStore, HostedClientError> {
    let loaded = rustls_native_certs::load_native_certs();
    roots_from_certs(loaded.certs)
}

/// Build a root store from DER certificates.
/// Skip a certificate that rustls refuses.
/// An empty store fails closed.
fn roots_from_certs(
    certs: Vec<CertificateDer<'static>>,
) -> Result<RootCertStore, HostedClientError> {
    let mut roots = RootCertStore::empty();
    for cert in certs {
        let _ = roots.add(cert);
    }
    if roots.is_empty() {
        return Err(HostedClientError::TlsFailed);
    }
    Ok(roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_native_roots_fail_closed() {
        assert_eq!(
            roots_from_certs(Vec::new()).expect_err("empty"),
            HostedClientError::TlsFailed
        );
    }

    #[test]
    fn native_roots_load_or_fail_closed() {
        match load_native_roots() {
            Ok(roots) => assert!(!roots.is_empty()),
            Err(err) => assert_eq!(err, HostedClientError::TlsFailed),
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    #[test]
    fn linux_native_loader_reads_roots_when_a_pem_bundle_is_present() {
        let present = [
            "/etc/ssl/certs/ca-certificates.crt",
            "/etc/pki/tls/certs/ca-bundle.crt",
            "/etc/ssl/cert.pem",
        ]
        .iter()
        .any(|path| std::path::Path::new(path).is_file());
        if present {
            let roots = load_native_roots().expect("linux openssl store");
            assert!(!roots.is_empty());
        } else {
            assert_eq!(
                load_native_roots().expect_err("no pem bundle"),
                HostedClientError::TlsFailed
            );
        }
    }

    #[test]
    fn refused_der_fails_closed() {
        let junk = CertificateDer::from(b"not-a-certificate".to_vec());
        assert_eq!(
            roots_from_certs(vec![junk]).expect_err("junk"),
            HostedClientError::TlsFailed
        );
    }
}
