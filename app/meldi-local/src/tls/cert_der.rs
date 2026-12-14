// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Hand-written X.509 certificate for the loopback listener.
//! The signature is ECDSA P-384 with SHA-384. That is carry LM-2.
//! Owner decision: Zachary Springer chose Option D in the Dev Tech Lead chat, 2026-12-14 11:18 CT, relayed by Dev Tech Lead.
//! See ADR-0014.
//! The key exchange on the socket stays X25519MLKEM768.
//! The private key stays in memory for this process. It is not logged.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use aws_lc_rs::encoding::AsDer;
use aws_lc_rs::rand::{self, SystemRandom};
use aws_lc_rs::signature::{EcdsaKeyPair, KeyPair, ECDSA_P384_SHA384_ASN1_SIGNING};

/// A loopback server certificate and its signing key.
/// Debug redacts the private key.
pub struct LoopbackCert {
    der: Vec<u8>,
    pkcs8: Vec<u8>,
    pin: [u8; 48],
}

impl fmt::Debug for LoopbackCert {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LoopbackCert { key: redacted }")
    }
}

impl Drop for LoopbackCert {
    fn drop(&mut self) {
        self.pkcs8.fill(0);
    }
}

impl LoopbackCert {
    pub fn der(&self) -> &[u8] {
        &self.der
    }

    pub fn pin(&self) -> &[u8; 48] {
        &self.pin
    }

    pub(crate) fn pkcs8(&self) -> &[u8] {
        &self.pkcs8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertError {
    Rand,
    Key,
    Encode,
    Time,
}

impl fmt::Display for CertError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Rand => "the certificate random source failed",
            Self::Key => "the certificate key failed",
            Self::Encode => "the certificate encoding failed",
            Self::Time => "the certificate time failed",
        };
        formatter.write_str(text)
    }
}

/// Mint one self-signed certificate for 127.0.0.1.
pub fn generate() -> Result<LoopbackCert, CertError> {
    let rng = SystemRandom::new();
    let doc = EcdsaKeyPair::generate_pkcs8(&ECDSA_P384_SHA384_ASN1_SIGNING, &rng)
        .map_err(|_| CertError::Key)?;
    let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P384_SHA384_ASN1_SIGNING, doc.as_ref())
        .map_err(|_| CertError::Key)?;
    let spki = key
        .public_key()
        .as_der()
        .map_err(|_| CertError::Key)?
        .as_ref()
        .to_vec();
    let mut serial = [0u8; 16];
    rand::fill(&mut serial).map_err(|_| CertError::Rand)?;
    if serial.iter().all(|byte| *byte == 0) {
        serial[15] = 1;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| CertError::Time)?
        .as_secs();
    let not_before = now.checked_sub(60).ok_or(CertError::Time)?;
    let not_after = now.checked_add(86_400).ok_or(CertError::Time)?;
    let tbs = tbs_certificate(&serial, not_before, not_after, &spki)?;
    let signature = key.sign(&rng, &tbs).map_err(|_| CertError::Key)?;
    let der = certificate(&tbs, signature.as_ref())?;
    let pin = sha384(&der);
    Ok(LoopbackCert {
        der,
        pkcs8: doc.as_ref().to_vec(),
        pin,
    })
}

fn sha384(bytes: &[u8]) -> [u8; 48] {
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA384, bytes);
    let mut out = [0u8; 48];
    out.copy_from_slice(digest.as_ref());
    out
}

fn tbs_certificate(
    serial: &[u8],
    not_before: u64,
    not_after: u64,
    spki: &[u8],
) -> Result<Vec<u8>, CertError> {
    let version = der_tlv(0xa0, &der_tlv(0x02, &[0x02])?)?;
    let serial = der_positive_integer(serial)?;
    let alg = algorithm_id()?;
    let name = directory_name()?;
    let validity = validity(not_before, not_after)?;
    let extensions = der_tlv(0xa3, &extensions()?)?;
    let mut body = Vec::new();
    push_all(
        &mut body,
        &[
            version.as_slice(),
            serial.as_slice(),
            alg.as_slice(),
            name.as_slice(),
            validity.as_slice(),
            name.as_slice(),
            spki,
            extensions.as_slice(),
        ],
    );
    der_tlv(0x30, &body)
}

fn certificate(tbs: &[u8], signature: &[u8]) -> Result<Vec<u8>, CertError> {
    let alg = algorithm_id()?;
    let sig = der_bit_string(signature)?;
    let mut body = Vec::new();
    push_all(&mut body, &[tbs, alg.as_slice(), sig.as_slice()]);
    der_tlv(0x30, &body)
}

fn algorithm_id() -> Result<Vec<u8>, CertError> {
    let oid = der_oid(&[1, 2, 840, 10045, 4, 3, 3])?;
    der_tlv(0x30, &oid)
}

fn directory_name() -> Result<Vec<u8>, CertError> {
    let cn = der_oid(&[2, 5, 4, 3])?;
    let value = der_tlv(0x13, b"127.0.0.1")?;
    let mut pair = Vec::new();
    push_all(&mut pair, &[cn.as_slice(), value.as_slice()]);
    let attr = der_tlv(0x30, &pair)?;
    let set = der_tlv(0x31, &attr)?;
    der_tlv(0x30, &set)
}

fn validity(not_before: u64, not_after: u64) -> Result<Vec<u8>, CertError> {
    let start = utc_time(not_before)?;
    let end = utc_time(not_after)?;
    let mut body = Vec::new();
    push_all(&mut body, &[start.as_slice(), end.as_slice()]);
    der_tlv(0x30, &body)
}

fn extensions() -> Result<Vec<u8>, CertError> {
    let san = extension(&der_oid(&[2, 5, 29, 17])?, false, &san_ip()?)?;
    let basic = extension(&der_oid(&[2, 5, 29, 19])?, true, &basic_constraints()?)?;
    let usage = extension(&der_oid(&[2, 5, 29, 15])?, true, &key_usage()?)?;
    let eku = extension(&der_oid(&[2, 5, 29, 37])?, false, &eku_server_auth()?)?;
    let mut body = Vec::new();
    push_all(
        &mut body,
        &[
            san.as_slice(),
            basic.as_slice(),
            usage.as_slice(),
            eku.as_slice(),
        ],
    );
    der_tlv(0x30, &body)
}

fn extension(oid: &[u8], critical: bool, value: &[u8]) -> Result<Vec<u8>, CertError> {
    let octet = der_tlv(0x04, value)?;
    let mut body = Vec::new();
    body.extend_from_slice(oid);
    if critical {
        body.extend(der_tlv(0x01, &[0xff])?);
    }
    body.extend(octet);
    der_tlv(0x30, &body)
}

fn san_ip() -> Result<Vec<u8>, CertError> {
    let ip = der_tlv(0x87, &[127, 0, 0, 1])?;
    der_tlv(0x30, &ip)
}

fn basic_constraints() -> Result<Vec<u8>, CertError> {
    der_tlv(0x30, &[])
}

fn key_usage() -> Result<Vec<u8>, CertError> {
    der_tlv(0x03, &[0x07, 0x80])
}

fn eku_server_auth() -> Result<Vec<u8>, CertError> {
    let oid = der_oid(&[1, 3, 6, 1, 5, 5, 7, 3, 1])?;
    der_tlv(0x30, &oid)
}

fn der_bit_string(content: &[u8]) -> Result<Vec<u8>, CertError> {
    let mut body = Vec::new();
    body.push(0);
    body.extend_from_slice(content);
    der_tlv(0x03, &body)
}

pub(crate) fn der_length(len: usize) -> Result<Vec<u8>, CertError> {
    if len < 128 {
        return Ok(vec![u8::try_from(len).map_err(|_| CertError::Encode)?]);
    }
    let raw = len.to_be_bytes();
    let mut start = 0;
    while start < raw.len() && raw[start] == 0 {
        start += 1;
    }
    if start == raw.len() {
        return Err(CertError::Encode);
    }
    let nbytes = raw.len() - start;
    if nbytes > 126 {
        return Err(CertError::Encode);
    }
    let mut out = Vec::new();
    out.push(
        0x80u8
            .checked_add(u8::try_from(nbytes).map_err(|_| CertError::Encode)?)
            .ok_or(CertError::Encode)?,
    );
    out.extend_from_slice(&raw[start..]);
    Ok(out)
}

pub(crate) fn der_positive_integer(bytes: &[u8]) -> Result<Vec<u8>, CertError> {
    if bytes.is_empty() || bytes.len() > 20 {
        return Err(CertError::Encode);
    }
    let mut content = bytes.to_vec();
    while content.len() > 1 && content[0] == 0 && content[1] < 0x80 {
        content.remove(0);
    }
    if content.first().is_some_and(|byte| *byte >= 0x80) {
        content.insert(0, 0);
    }
    if content.len() > 20 {
        return Err(CertError::Encode);
    }
    der_tlv(0x02, &content)
}

fn der_tlv(tag: u8, body: &[u8]) -> Result<Vec<u8>, CertError> {
    let mut out = Vec::new();
    out.push(tag);
    out.extend(der_length(body.len())?);
    out.extend_from_slice(body);
    Ok(out)
}

fn der_oid(arcs: &[u64]) -> Result<Vec<u8>, CertError> {
    if arcs.len() < 2 {
        return Err(CertError::Encode);
    }
    let head = arcs[0]
        .checked_mul(40)
        .and_then(|value| value.checked_add(arcs[1]))
        .ok_or(CertError::Encode)?;
    if head > 127 {
        return Err(CertError::Encode);
    }
    let mut body = vec![u8::try_from(head).map_err(|_| CertError::Encode)?];
    for arc in &arcs[2..] {
        push_base128(&mut body, *arc)?;
    }
    der_tlv(0x06, &body)
}

fn push_base128(out: &mut Vec<u8>, mut value: u64) -> Result<(), CertError> {
    let mut stack = [0u8; 10];
    let mut count = 0;
    stack[count] = u8::try_from(value & 0x7f).map_err(|_| CertError::Encode)?;
    count += 1;
    value >>= 7;
    while value > 0 {
        if count >= stack.len() {
            return Err(CertError::Encode);
        }
        let piece = (value & 0x7f) | 0x80;
        stack[count] = u8::try_from(piece).map_err(|_| CertError::Encode)?;
        count += 1;
        value >>= 7;
    }
    while count > 0 {
        count -= 1;
        out.push(stack[count]);
    }
    Ok(())
}

fn push_all(out: &mut Vec<u8>, parts: &[&[u8]]) {
    for part in parts {
        out.extend_from_slice(part);
    }
}

fn utc_time(unix: u64) -> Result<Vec<u8>, CertError> {
    let (year, month, day, hour, minute, second) = civil_utc(unix)?;
    if !(1950..2050).contains(&year) {
        return Err(CertError::Time);
    }
    let yy = if year >= 2000 {
        year - 2000
    } else {
        year - 1900
    };
    let mut text = Vec::with_capacity(13);
    push_digits(&mut text, yy, 2)?;
    push_digits(&mut text, u64::from(month), 2)?;
    push_digits(&mut text, u64::from(day), 2)?;
    push_digits(&mut text, u64::from(hour), 2)?;
    push_digits(&mut text, u64::from(minute), 2)?;
    push_digits(&mut text, u64::from(second), 2)?;
    text.push(b'Z');
    der_tlv(0x17, &text)
}

fn push_digits(out: &mut Vec<u8>, mut value: u64, width: usize) -> Result<(), CertError> {
    let mut buf = [0u8; 8];
    if width > buf.len() {
        return Err(CertError::Encode);
    }
    for index in (0..width).rev() {
        buf[index] = b'0' + u8::try_from(value % 10).map_err(|_| CertError::Encode)?;
        value /= 10;
    }
    if value != 0 {
        return Err(CertError::Encode);
    }
    out.extend_from_slice(&buf[..width]);
    Ok(())
}

fn civil_utc(unix: u64) -> Result<(u64, u8, u8, u8, u8, u8), CertError> {
    let seconds = unix % 86_400;
    let days = unix / 86_400;
    let hour = u8::try_from(seconds / 3600).map_err(|_| CertError::Time)?;
    let minute = u8::try_from((seconds % 3600) / 60).map_err(|_| CertError::Time)?;
    let second = u8::try_from(seconds % 60).map_err(|_| CertError::Time)?;
    let z = i64::try_from(days)
        .map_err(|_| CertError::Time)?
        .checked_add(719_468)
        .ok_or(CertError::Time)?;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = u8::try_from(doy - (153 * mp + 2) / 5 + 1).map_err(|_| CertError::Time)?;
    let month = u8::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).map_err(|_| CertError::Time)?;
    let year = if month <= 2 { year + 1 } else { year };
    if year < 0 {
        return Err(CertError::Time);
    }
    Ok((
        u64::try_from(year).map_err(|_| CertError::Time)?,
        month,
        day,
        hour,
        minute,
        second,
    ))
}

/// Check the self-signature. The public key is the SPKI in the certificate.
#[cfg(test)]
pub(crate) fn verify_self_signed(der: &[u8]) -> Result<(), CertError> {
    let (outer_tag, outer) = read_body(der)?;
    if outer_tag != 0x30 {
        return Err(CertError::Encode);
    }
    let (tbs, rest) = take(outer)?;
    let (_algorithm, rest) = take(rest)?;
    let (signature_tlv, rest) = take(rest)?;
    if !rest.is_empty() {
        return Err(CertError::Encode);
    }
    let (signature_tag, signature_body) = read_body(signature_tlv)?;
    if signature_tag != 0x03 || signature_body.first() != Some(&0) {
        return Err(CertError::Encode);
    }
    let signature = &signature_body[1..];
    let (tbs_tag, tbs_body) = read_body(tbs)?;
    if tbs_tag != 0x30 {
        return Err(CertError::Encode);
    }
    let spki = nth(tbs_body, 6)?;
    aws_lc_rs::signature::UnparsedPublicKey::new(
        &aws_lc_rs::signature::ECDSA_P384_SHA384_ASN1,
        spki,
    )
    .verify(tbs, signature)
    .map_err(|_| CertError::Key)
}

#[cfg(test)]
fn take(input: &[u8]) -> Result<(&[u8], &[u8]), CertError> {
    let end = tlv_end(input)?;
    Ok((&input[..end], &input[end..]))
}

#[cfg(test)]
fn read_body(input: &[u8]) -> Result<(u8, &[u8]), CertError> {
    if input.is_empty() {
        return Err(CertError::Encode);
    }
    let end = tlv_end(input)?;
    let header = header_len(input)?;
    Ok((input[0], &input[header..end]))
}

#[cfg(test)]
fn nth(input: &[u8], index: usize) -> Result<&[u8], CertError> {
    let mut rest = input;
    for current in 0..=index {
        if rest.is_empty() {
            return Err(CertError::Encode);
        }
        let (element, next) = take(rest)?;
        if current == index {
            return Ok(element);
        }
        rest = next;
    }
    Err(CertError::Encode)
}

#[cfg(test)]
fn tlv_end(input: &[u8]) -> Result<usize, CertError> {
    let header = header_len(input)?;
    let (len, _) = read_len(&input[1..])?;
    header.checked_add(len).ok_or(CertError::Encode)
}

#[cfg(test)]
fn header_len(input: &[u8]) -> Result<usize, CertError> {
    if input.len() < 2 {
        return Err(CertError::Encode);
    }
    let (_, len_bytes) = read_len(&input[1..])?;
    1usize.checked_add(len_bytes).ok_or(CertError::Encode)
}

#[cfg(test)]
fn read_len(input: &[u8]) -> Result<(usize, usize), CertError> {
    let first = *input.first().ok_or(CertError::Encode)?;
    if first < 128 {
        return Ok((usize::from(first), 1));
    }
    let count = usize::from(first & 0x7f);
    if count == 0 || count > 3 || input.len() < 1 + count {
        return Err(CertError::Encode);
    }
    let mut value: usize = 0;
    for byte in &input[1..1 + count] {
        value = value
            .checked_mul(256)
            .and_then(|next| next.checked_add(usize::from(*byte)))
            .ok_or(CertError::Encode)?;
    }
    Ok((value, 1 + count))
}

#[cfg(test)]
mod tests {
    use super::{der_length, der_positive_integer, generate, verify_self_signed, CertError};

    #[test]
    fn length_encoding_covers_the_boundaries() {
        assert_eq!(der_length(127).expect("127"), vec![127]);
        assert_eq!(der_length(128).expect("128"), vec![0x81, 128]);
        assert_eq!(der_length(255).expect("255"), vec![0x81, 255]);
        assert_eq!(der_length(256).expect("256"), vec![0x82, 1, 0]);
        assert_eq!(der_length(65535).expect("65535"), vec![0x82, 255, 255]);
        assert_eq!(der_length(65536).expect("65536"), vec![0x83, 1, 0, 0]);
    }

    #[test]
    fn serial_handles_the_high_bit_and_leading_zeros() {
        let high = der_positive_integer(&[0x80, 0x01]).expect("high");
        assert_eq!(high, vec![0x02, 0x03, 0x00, 0x80, 0x01]);
        let zeros = der_positive_integer(&[0x00, 0x00, 0x01]).expect("zeros");
        assert_eq!(zeros, vec![0x02, 0x01, 0x01]);
        let keep = der_positive_integer(&[0x00, 0x80]).expect("keep");
        assert_eq!(keep, vec![0x02, 0x02, 0x00, 0x80]);
        assert_eq!(der_positive_integer(&[0u8; 21]), Err(CertError::Encode));
    }

    #[test]
    fn many_certificates_encode() {
        for _ in 0..8 {
            let cert = generate().expect("cert");
            verify_self_signed(cert.der()).expect("verify");
            assert_eq!(cert.pin().len(), 48);
            assert!(!format!("{cert:?}").contains("pkcs"));
            rustls_accepts(&cert);
        }
    }

    #[test]
    fn the_fields_match_the_rcgen_oracle() {
        use std::net::{IpAddr, Ipv4Addr};

        use rcgen::{
            CertificateParams, DistinguishedName, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair,
            KeyUsagePurpose, SanType, PKCS_ECDSA_P384_SHA384,
        };

        let key = KeyPair::generate_for(&PKCS_ECDSA_P384_SHA384).expect("key");
        let mut name = DistinguishedName::new();
        name.push(DnType::CommonName, "127.0.0.1");
        let mut params = CertificateParams::default();
        params.distinguished_name = name;
        params.subject_alt_names = vec![SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST))];
        params.is_ca = IsCa::ExplicitNoCa;
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.use_authority_key_identifier_extension = false;
        let reference = params.self_signed(&key).expect("rcgen").der().to_vec();
        let ours = generate().expect("ours");
        assert_eq!(
            field_bytes(&reference, &[2, 5, 29, 15]),
            field_bytes(ours.der(), &[2, 5, 29, 15])
        );
        assert_eq!(
            field_bytes(&reference, &[2, 5, 29, 37]),
            field_bytes(ours.der(), &[2, 5, 29, 37])
        );
        assert_eq!(
            field_bytes(&reference, &[2, 5, 29, 17]),
            field_bytes(ours.der(), &[2, 5, 29, 17])
        );
        assert_eq!(
            field_bytes(&reference, &[2, 5, 29, 19]),
            field_bytes(ours.der(), &[2, 5, 29, 19])
        );
        assert_eq!(field_bytes(ours.der(), &[2, 5, 29, 19]), vec![0x30, 0x00]);
        let oid = field_oid(&reference);
        assert_eq!(oid, field_oid(ours.der()));
        assert!(reference.windows(9).any(|window| window == b"127.0.0.1"));
        assert!(ours.der().windows(9).any(|window| window == b"127.0.0.1"));
    }

    fn rustls_accepts(cert: &super::LoopbackCert) {
        use std::sync::Arc;

        use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
        use rustls::server::ServerConfig;

        let der = CertificateDer::from(cert.der().to_vec());
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(cert.pkcs8().to_vec()));
        ServerConfig::builder_with_provider(Arc::new(crate::local_provider()))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .expect("tls")
            .with_no_client_auth()
            .with_single_cert(vec![der], key)
            .expect("rustls accepts the certificate");
    }

    fn field_oid(der: &[u8]) -> Vec<u8> {
        let needle = [0x06u8, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03];
        assert!(
            der.windows(needle.len()).any(|window| window == needle),
            "missing ecdsa-with-SHA384"
        );
        needle.to_vec()
    }

    fn field_bytes(der: &[u8], arcs: &[u64]) -> Vec<u8> {
        let oid = super::der_oid(arcs).expect("oid");
        let start = der
            .windows(oid.len())
            .position(|window| window == oid)
            .expect("extension oid");
        let mut after = &der[start + oid.len()..];
        let (tag, _) = super::read_body(after).expect("next");
        if tag == 0x01 {
            let end = super::tlv_end(after).expect("bool");
            after = &after[end..];
        }
        let (tag, body) = super::read_body(after).expect("extension value");
        assert_eq!(tag, 0x04, "extension value is an octet string");
        body.to_vec()
    }
}
