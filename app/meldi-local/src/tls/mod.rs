// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Loopback TLS helpers.
//! The certificate signature is ECDSA P-384 with SHA-384.
//! That classical signature is carry LM-2.
//! Zachary approved Option D on 2026-12-14.
//! The client pin covers the certificate.

pub mod cert_der;
