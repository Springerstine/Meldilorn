// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Loopback TLS helpers.
//! The certificate signature is ECDSA P-384 with SHA-384.
//! That classical signature is carry LM-2.
//! Owner decision: Zachary Springer chose Option D in the Dev Tech Lead chat, 2026-12-14 11:18 CT, relayed by Dev Tech Lead.
//! See ADR-0014.
//! The client pin covers the certificate.

pub mod cert_der;
