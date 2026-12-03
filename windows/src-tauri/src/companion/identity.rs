//! This computer's identity for phones and other computers: a P-256 key in Windows' key store and
//! a self-signed certificate, the counterpart of the Mac's `identity.p12`.
//!
//! The private key never leaves Windows: it's a persisted, non-exportable key in the Microsoft
//! Software Key Storage Provider, kept in the owner's profile, and every signature (TLS handshakes,
//! the certificate itself) is made by Windows. Only the certificate is saved, as
//! `Companion\identity.cer` in EditR's support folder; phones pin its SHA-256.
use base64::Engine;
use ring::digest::{SHA256, digest};
use rustls::pki_types::CertificateDer;
use rustls::sign::{CertifiedKey, Signer, SigningKey};
use rustls::{SignatureAlgorithm, SignatureScheme};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use windows::Win32::Foundation::NTE_BAD_KEYSET;
use windows::Win32::Security::Cryptography::{
    BCRYPT_ECCPUBLIC_BLOB, BCRYPT_ECDSA_P256_ALGORITHM, CERT_KEY_SPEC, MS_KEY_STORAGE_PROVIDER,
    NCRYPT_FLAGS, NCRYPT_HANDLE, NCRYPT_KEY_HANDLE, NCRYPT_PROV_HANDLE, NCRYPT_SILENT_FLAG,
    NCryptCreatePersistedKey, NCryptDeleteKey, NCryptExportKey, NCryptFinalizeKey,
    NCryptFreeObject, NCryptOpenKey, NCryptOpenStorageProvider, NCryptSignHash,
};
use windows::core::HSTRING;

/// A key in Windows' key store. Signing with it is safe from any thread.
struct CngKey {
    handle: NCRYPT_KEY_HANDLE,
    /// The public key as an uncompressed point: 0x04, X, Y.
    point: Vec<u8>,
}

// SAFETY: a CNG key handle may be used from any thread; Windows serialises access to the key.
unsafe impl Send for CngKey {}
unsafe impl Sync for CngKey {}

impl Drop for CngKey {
    fn drop(&mut self) {
        // SAFETY: the handle came from NCryptOpenKey or NCryptCreatePersistedKey and is freed once.
        let _ = unsafe { NCryptFreeObject(NCRYPT_HANDLE(self.handle.0)) };
    }
}

impl std::fmt::Debug for CngKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CngKey")
    }
}

impl CngKey {
    /// ECDSA P-256 with SHA-256 over `message`, DER-encoded as TLS and X.509 expect.
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, String> {
        let hash = digest(&SHA256, message);
        let mut raw = [0u8; 64];
        let mut size = 0u32;
        // SAFETY: the handle is live, and `raw` is large enough for a P-256 signature.
        unsafe {
            NCryptSignHash(
                self.handle,
                None,
                hash.as_ref(),
                Some(&mut raw),
                &mut size,
                NCRYPT_SILENT_FLAG,
            )
        }
        .map_err(|e| format!("Windows couldn't sign with EditR's connection key. {e}"))?;
        if size != 64 {
            return Err("Windows returned an unexpected signature.".into());
        }
        Ok(der_signature(&raw))
    }
}

/// This computer's key and certificate.
#[derive(Clone)]
pub struct Identity {
    key: Arc<CngKey>,
    pub cert: CertificateDer<'static>,
    /// SHA-256 of the certificate, in lowercase hex: what phones pin.
    pub fingerprint: String,
}

impl Identity {
    /// Load the key and certificate, making them the first time.
    pub fn load(support: &Path) -> Result<Identity, String> {
        let key = Arc::new(open_key(&key_name(support), true)?);
        let file = certificate_file(support);
        // A certificate is reused only while it still carries this key, so a key removed from
        // Windows (or a support folder copied to another PC) gets a fresh certificate.
        let cert = match std::fs::read(&file) {
            Ok(der) if contains(&der, &key.point) => der,
            _ => {
                let der = make_certificate(&key)?;
                if let Some(dir) = file.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                let temporary = file.with_extension("cer.new");
                std::fs::write(&temporary, &der).map_err(|e| e.to_string())?;
                std::fs::rename(&temporary, &file).map_err(|e| e.to_string())?;
                der
            }
        };
        Ok(Identity {
            fingerprint: fingerprint(&cert),
            cert: CertificateDer::from(cert),
            key,
        })
    }

    /// Remove the key from Windows and the certificate from the support folder. For tests, and
    /// for a copy of EditR run with its own support folder.
    pub fn delete(support: &Path) {
        if let Ok(key) = open_key(&key_name(support), false) {
            // SAFETY: NCryptDeleteKey frees the handle, so it mustn't be freed again.
            let handle = key.handle;
            std::mem::forget(key);
            let _ = unsafe { NCryptDeleteKey(handle, 0) };
        }
        let _ = std::fs::remove_file(certificate_file(support));
    }

    /// The public key as base64, sent as the answer key when this computer pairs with another.
    pub fn public_key(&self) -> String {
        base64::engine::general_purpose::STANDARD.encode(&self.key.point)
    }

    /// The key and certificate for rustls, on either end of a connection.
    pub fn certified(&self) -> Arc<CertifiedKey> {
        Arc::new(CertifiedKey::new(
            vec![self.cert.clone()],
            Arc::new(TlsKey(self.key.clone())),
        ))
    }

    #[cfg(test)]
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, String> {
        self.key.sign(message)
    }
}

fn certificate_file(support: &Path) -> PathBuf {
    support.join("Companion").join("identity.cer")
}

/// The key's name in Windows. EditR's own support folder uses "EditR Companion"; a copy run with
/// another support folder (`EDITR_SUPPORT_DIR`, as tests do) gets a key of its own.
fn key_name(support: &Path) -> String {
    let default = std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("EditR"));
    if default.as_deref() == Some(support) {
        return "EditR Companion".into();
    }
    let path = support.to_string_lossy().to_lowercase();
    let hash = hex(digest(&SHA256, path.as_bytes()).as_ref());
    format!("EditR Companion {}", &hash[..16])
}

fn open_key(name: &str, create: bool) -> Result<CngKey, String> {
    let fail = |e: windows::core::Error| format!("EditR couldn't open its connection key. {e}");
    let mut provider = NCRYPT_PROV_HANDLE::default();
    // SAFETY: plain CNG calls; every handle is freed below or owned by the returned CngKey.
    unsafe {
        NCryptOpenStorageProvider(&mut provider, MS_KEY_STORAGE_PROVIDER, 0).map_err(fail)?;
        let name = HSTRING::from(name);
        let mut handle = NCRYPT_KEY_HANDLE::default();
        let opened = NCryptOpenKey(
            provider,
            &mut handle,
            &name,
            CERT_KEY_SPEC(0),
            NCRYPT_SILENT_FLAG,
        );
        let result = match opened {
            Ok(()) => Ok(handle),
            Err(e) if e.code() == NTE_BAD_KEYSET && create => {
                // Persisted keys from this provider can't be exported unless asked for, so the
                // private key stays in Windows.
                NCryptCreatePersistedKey(
                    provider,
                    &mut handle,
                    BCRYPT_ECDSA_P256_ALGORITHM,
                    &name,
                    CERT_KEY_SPEC(0),
                    NCRYPT_FLAGS(0),
                )
                .and_then(|()| NCryptFinalizeKey(handle, NCRYPT_SILENT_FLAG))
                .map(|()| handle)
                .map_err(fail)
            }
            Err(e) => Err(fail(e)),
        };
        let _ = NCryptFreeObject(NCRYPT_HANDLE(provider.0));
        let handle = result?;
        match public_point(handle) {
            Ok(point) => Ok(CngKey { handle, point }),
            Err(e) => {
                let _ = NCryptFreeObject(NCRYPT_HANDLE(handle.0));
                Err(e)
            }
        }
    }
}

/// The public half of a P-256 key: a BCRYPT_ECCKEY_BLOB (magic, size, X, Y) made into 04‖X‖Y.
unsafe fn public_point(handle: NCRYPT_KEY_HANDLE) -> Result<Vec<u8>, String> {
    let mut blob = [0u8; 8 + 64];
    let mut size = 0u32;
    // SAFETY: `blob` is large enough for a P-256 public key blob.
    unsafe {
        NCryptExportKey(
            handle,
            None,
            BCRYPT_ECCPUBLIC_BLOB,
            None,
            Some(&mut blob),
            &mut size,
            NCRYPT_SILENT_FLAG,
        )
    }
    .map_err(|e| format!("EditR couldn't read its connection key. {e}"))?;
    let length = u32::from_le_bytes([blob[4], blob[5], blob[6], blob[7]]) as usize;
    if size as usize != 8 + 64 || length != 32 {
        return Err("EditR's connection key isn't a P-256 key.".into());
    }
    let mut point = Vec::with_capacity(65);
    point.push(4);
    point.extend_from_slice(&blob[8..72]);
    Ok(point)
}

/// The key as rcgen sees it, to sign the certificate.
struct CertKey<'a>(&'a CngKey);

impl rcgen::PublicKeyData for CertKey<'_> {
    fn der_bytes(&self) -> &[u8] {
        &self.0.point
    }
    fn algorithm(&self) -> &'static rcgen::SignatureAlgorithm {
        &rcgen::PKCS_ECDSA_P256_SHA256
    }
}

impl rcgen::SigningKey for CertKey<'_> {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, rcgen::Error> {
        self.0
            .sign(message)
            .map_err(|_| rcgen::Error::RemoteKeyError)
    }
}

/// A self-signed certificate for "EditR", good for twenty years, as the Mac's.
fn make_certificate(key: &CngKey) -> Result<Vec<u8>, String> {
    let mut params =
        rcgen::CertificateParams::new(Vec::<String>::new()).map_err(|e| e.to_string())?;
    params.distinguished_name = rcgen::DistinguishedName::new();
    params
        .distinguished_name
        .push(rcgen::DnType::CommonName, "EditR");
    let year = this_year();
    params.not_before = rcgen::date_time_ymd(year - 1, 1, 1);
    params.not_after = rcgen::date_time_ymd(year + 20, 1, 1);
    let mut serial = [0u8; 16];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut serial)
        .map_err(|_| "Windows couldn't make random numbers.".to_string())?;
    serial[0] &= 0x7f;
    params.serial_number = Some(rcgen::SerialNumber::from(serial.to_vec()));
    let cert = params
        .self_signed(&CertKey(key))
        .map_err(|e| format!("EditR couldn't make its certificate. {e}"))?;
    Ok(cert.der().to_vec())
}

fn this_year() -> i32 {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    1970 + (seconds / 31_556_952) as i32
}

/// The key as rustls sees it.
#[derive(Debug)]
struct TlsKey(Arc<CngKey>);

impl SigningKey for TlsKey {
    fn choose_scheme(&self, offered: &[SignatureScheme]) -> Option<Box<dyn Signer>> {
        offered
            .contains(&SignatureScheme::ECDSA_NISTP256_SHA256)
            .then(|| Box::new(TlsSigner(self.0.clone())) as Box<dyn Signer>)
    }
    fn algorithm(&self) -> SignatureAlgorithm {
        SignatureAlgorithm::ECDSA
    }
}

#[derive(Debug)]
struct TlsSigner(Arc<CngKey>);

impl Signer for TlsSigner {
    fn sign(&self, message: &[u8]) -> Result<Vec<u8>, rustls::Error> {
        self.0.sign(message).map_err(rustls::Error::General)
    }
    fn scheme(&self) -> SignatureScheme {
        SignatureScheme::ECDSA_NISTP256_SHA256
    }
}

/// r‖s as an ASN.1 sequence of two integers.
fn der_signature(raw: &[u8; 64]) -> Vec<u8> {
    fn integer(bytes: &[u8], out: &mut Vec<u8>) {
        let start = bytes
            .iter()
            .position(|&b| b != 0)
            .unwrap_or(bytes.len() - 1);
        let bytes = &bytes[start..];
        let pad = bytes[0] & 0x80 != 0;
        out.push(0x02);
        out.push((bytes.len() + usize::from(pad)) as u8);
        if pad {
            out.push(0);
        }
        out.extend_from_slice(bytes);
    }
    let mut body = Vec::with_capacity(72);
    integer(&raw[..32], &mut body);
    integer(&raw[32..], &mut body);
    let mut out = vec![0x30, body.len() as u8];
    out.extend(body);
    out
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// SHA-256 of a certificate, in lowercase hex.
pub fn fingerprint(der: &[u8]) -> String {
    hex(digest(&SHA256, der).as_ref())
}

/// The number both screens show while pairing. A phone talking to an impostor, or an impostor
/// talking to this computer, sees a different number.
pub fn pairing_number(computer: &str, phone: &str) -> String {
    let hash = digest(&SHA256, format!("editr-pair|{computer}|{phone}").as_bytes());
    let b = hash.as_ref();
    let value = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) % 1_000_000;
    format!("{value:06}")
}

/// Check an answer signed with a phone's answer key: ECDSA P-256 with SHA-256, DER, both base64.
pub fn verify(message: &str, signature: &str, key: &str) -> bool {
    let b64 = base64::engine::general_purpose::STANDARD;
    let (Ok(key), Ok(signature)) = (b64.decode(key), b64.decode(signature)) else {
        return false;
    };
    ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_ASN1, key)
        .verify(message.as_bytes(), &signature)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairing_numbers_match_the_mac() {
        // The Mac's pairingNumber, worked by hand: the first four bytes of the SHA-256, modulo a
        // million, with leading zeros.
        let n = pairing_number("aa", "bb");
        assert_eq!(n.len(), 6);
        let hash = digest(&SHA256, b"editr-pair|aa|bb");
        let b = hash.as_ref();
        let expected = (u32::from_be_bytes([b[0], b[1], b[2], b[3]]) % 1_000_000).to_string();
        assert_eq!(n.trim_start_matches('0'), expected.trim_start_matches('0'));
        assert_ne!(pairing_number("aa", "bb"), pairing_number("bb", "aa"));
    }

    #[test]
    fn der_signatures_pad_and_trim() {
        let mut raw = [0u8; 64];
        raw[31] = 1;
        raw[32] = 0x80;
        let der = der_signature(&raw);
        assert_eq!(&der[..5], &[0x30, 38, 0x02, 1, 1]);
        assert_eq!(&der[5..8], &[0x02, 33, 0]);
    }

    #[test]
    fn answers_are_checked_against_the_phone_key() {
        use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        let b64 = base64::engine::general_purpose::STANDARD;
        let key = b64.encode(pair.public_key().as_ref());
        let message = "editr-answer|r1|allow|";
        let signature = b64.encode(pair.sign(&rng, message.as_bytes()).unwrap().as_ref());
        assert!(verify(message, &signature, &key));
        assert!(!verify("editr-answer|r1|deny|", &signature, &key));
        assert!(!verify(message, "not base64!", &key));
    }

    #[test]
    fn the_key_stays_in_windows_and_signs_a_valid_certificate() {
        let dir = tempfile::TempDir::new().unwrap();
        let first = Identity::load(dir.path()).unwrap();
        // Loading again finds the same key and reuses the certificate.
        let again = Identity::load(dir.path()).unwrap();
        assert_eq!(first.fingerprint, again.fingerprint);
        assert_eq!(first.fingerprint, fingerprint(&first.cert));
        // The certificate parses as TLS will read it, and the key's signatures check out against
        // the public key it carries. (The end-to-end test does a real handshake.)
        rustls::server::ParsedCertificate::try_from(&first.cert).unwrap();
        let message = b"handshake";
        let signature = first.sign(message).unwrap();
        ring::signature::UnparsedPublicKey::new(
            &ring::signature::ECDSA_P256_SHA256_ASN1,
            &first.key.point,
        )
        .verify(message, &signature)
        .unwrap();
        // A damaged certificate is replaced, with the same key.
        std::fs::write(certificate_file(dir.path()), b"junk").unwrap();
        let fresh = Identity::load(dir.path()).unwrap();
        assert_ne!(fresh.fingerprint, first.fingerprint);
        assert_eq!(fresh.public_key(), first.public_key());
        Identity::delete(dir.path());
        assert!(!certificate_file(dir.path()).exists());
        assert!(open_key(&key_name(dir.path()), false).is_err());
    }
}
