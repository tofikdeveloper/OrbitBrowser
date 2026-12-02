use base64::{Engine as _, engine::general_purpose::STANDARD};
use p256::ecdsa::{Signature, VerifyingKey, signature::hazmat::PrehashVerifier};
use prost::Message;
use rsa::{RsaPublicKey, pkcs8::DecodePublicKey};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::Duration,
};
type Result<T> = std::result::Result<T, String>;
#[derive(Clone, PartialEq, Message)]
struct Proof {
    #[prost(bytes = "vec", tag = "1")]
    key: Vec<u8>,
    #[prost(bytes = "vec", tag = "2")]
    signature: Vec<u8>,
}
#[derive(Clone, PartialEq, Message)]
struct Header {
    #[prost(message, repeated, tag = "2")]
    rsa: Vec<Proof>,
    #[prost(message, repeated, tag = "3")]
    ecdsa: Vec<Proof>,
    #[prost(bytes = "vec", tag = "10000")]
    signed: Vec<u8>,
}
#[derive(Clone, PartialEq, Message)]
struct Signed {
    #[prost(bytes = "vec", tag = "1")]
    id: Vec<u8>,
}
pub fn extension_id(input: &str) -> Option<String> {
    let input = input.trim();
    let valid = |s: &str| s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b));
    if valid(input) {
        return Some(input.into());
    }
    let url = url::Url::parse(input).ok()?;
    if url.scheme() != "https"
        || !matches!(
            url.host_str(),
            Some("chromewebstore.google.com" | "chrome.google.com")
        )
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let id = url.path().trim_end_matches('/').rsplit('/').next()?;
    valid(id).then(|| id.into())
}
fn key_id(key: &[u8]) -> String {
    Sha256::digest(key)[..16]
        .iter()
        .flat_map(|b| [(b'a' + (b >> 4)) as char, (b'a' + (b & 15)) as char])
        .collect()
}
fn verify<'a>(bytes: &'a [u8], expected: &str) -> Result<(&'a [u8], Vec<u8>)> {
    if bytes.len() < 12
        || &bytes[..4] != b"Cr24"
        || u32::from_le_bytes(bytes[4..8].try_into().unwrap()) != 3
    {
        return Err(
            "Sklep nie zwrócił paczki CRX3. Rozszerzenie może wymagać innej wersji silnika.".into(),
        );
    }
    let length = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    if length > 1_048_576 || 12 + length >= bytes.len() {
        return Err("Nieprawidłowy nagłówek paczki.".into());
    }
    let header =
        Header::decode(&bytes[12..12 + length]).map_err(|_| "Uszkodzony nagłówek CRX3.")?;
    let signed =
        Signed::decode(header.signed.as_slice()).map_err(|_| "Nieprawidłowe dane podpisu.")?;
    if signed.id.len() != 16
        || signed
            .id
            .iter()
            .flat_map(|b| [(b'a' + (b >> 4)) as char, (b'a' + (b & 15)) as char])
            .collect::<String>()
            != expected
    {
        return Err("Identyfikator paczki nie odpowiada wybranemu rozszerzeniu.".into());
    }
    let archive = &bytes[12 + length..];
    // Hash the signed data in place instead of copying the whole archive again.
    let digest = Sha256::new()
        .chain_update(b"CRX3 SignedData\0")
        .chain_update((header.signed.len() as u32).to_le_bytes())
        .chain_update(&header.signed)
        .chain_update(archive)
        .finalize();
    for proof in &header.rsa {
        if key_id(&proof.key) != expected {
            continue;
        }
        if let Ok(key) = RsaPublicKey::from_public_key_der(&proof.key) {
            if let Ok(signature) = rsa::pkcs1v15::Signature::try_from(proof.signature.as_slice()) {
                if rsa::pkcs1v15::VerifyingKey::<Sha256>::new(key)
                    .verify_prehash(&digest, &signature)
                    .is_ok()
                {
                    return Ok((archive, proof.key.clone()));
                }
            }
        }
    }
    for proof in &header.ecdsa {
        if key_id(&proof.key) != expected {
            continue;
        }
        if let (Ok(key), Ok(signature)) = (
            VerifyingKey::from_public_key_der(&proof.key),
            Signature::from_der(&proof.signature),
        ) {
            if key.verify_prehash(&digest, &signature).is_ok() {
                return Ok((archive, proof.key.clone()));
            }
        }
    }
    Err("Podpis rozszerzenia jest nieprawidłowy. Paczka nie została otwarta.".into())
}
fn unpack(archive: &[u8], key: &[u8], dir: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))
        .map_err(|_| "Nieprawidłowe archiwum rozszerzenia.")?;
    if zip.len() > 6000 {
        return Err("Rozszerzenie zawiera zbyt wiele plików.".into());
    }
    let mut total = 0u64;
    let mut paths = HashSet::new();
    for i in 0..zip.len() {
        let file = zip.by_index(i).map_err(|e| e.to_string())?;
        total = total
            .checked_add(file.size())
            .ok_or("Archiwum jest za duże.")?;
        if total > 1024 * 1048576 {
            return Err("Rozszerzenie przekracza 1 GiB po rozpakowaniu.".into());
        }
        if file.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            return Err("Archiwum zawiera dowiązanie.".into());
        }
        let relative = file
            .enclosed_name()
            .ok_or("Niebezpieczna ścieżka archiwum.")?
            .to_path_buf();
        for component in relative.components() {
            let s = component.as_os_str().to_string_lossy();
            let stem = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
            if s.contains([':', '\\'])
                || s.chars().any(char::is_control)
                || s.ends_with(['.', ' '])
                || [
                    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6",
                    "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7",
                    "LPT8", "LPT9",
                ]
                .contains(&stem.as_str())
            {
                return Err("Niedozwolona nazwa pliku w paczce.".into());
            }
        }
        if !paths.insert(relative.to_string_lossy().to_lowercase()) {
            return Err("Paczka zawiera powtórzone nazwy plików.".into());
        }
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // Sizes in the archive can lie: count what is really written.
    let mut left: u64 = 1024 * 1048576;
    for i in 0..zip.len() {
        let mut file = zip.by_index(i).map_err(|e| e.to_string())?;
        if file.name().split('/').next() == Some("_metadata") {
            continue;
        }
        let dest = dir.join(file.enclosed_name().ok_or("Nieprawidłowa ścieżka.")?);
        if file.is_dir() {
            std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(dest)
                .map_err(|e| e.to_string())?;
            let cap = left.min(512 * 1048576);
            let size = std::io::copy(&mut file.by_ref().take(cap + 1), &mut out)
                .map_err(|e| e.to_string())?;
            if size > cap {
                return Err("Rozszerzenie jest za duże po rozpakowaniu.".into());
            }
            left -= size;
        }
    }
    let manifest = dir.join("manifest.json");
    let bytes = std::fs::read(&manifest).map_err(|_| "W paczce nie ma manifest.json.")?;
    if bytes.len() > 1048576 {
        return Err("Manifest jest za duży.".into());
    }
    let mut data: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|_| "Uszkodzony manifest rozszerzenia.")?;
    data["key"] = serde_json::json!(STANDARD.encode(key));
    std::fs::write(
        manifest,
        serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
pub fn download(input: &str, root: &Path, version: &str) -> Result<PathBuf> {
    let id = extension_id(input)
        .ok_or("Wklej link z Chrome Web Store lub 32-literowy identyfikator rozszerzenia.")?;
    let mut url = url::Url::parse("https://clients2.google.com/service/update2/crx").unwrap();
    url.query_pairs_mut()
        .append_pair("response", "redirect")
        .append_pair("prodversion", version)
        .append_pair("acceptformat", "crx3")
        .append_pair("x", &format!("id={id}&installsource=ondemand&uc"));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(5)
        .timeout_global(Some(Duration::from_secs(600)))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into();
    let mut response = agent
        .get(url.as_str())
        .call()
        .map_err(|e| format!("Nie można pobrać rozszerzenia ze sklepu Chrome: {e}"))?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(256 * 1048576)
        .read_to_vec()
        .map_err(|e| format!("Pobieranie paczki nie powiodło się: {e}"))?;
    let (archive, key) = verify(&bytes, &id)?;
    let dir = root
        .join("Extensions")
        .join(format!("{id}-{}", uuid::Uuid::new_v4()))
        .join("extension");
    unpack(archive, &key, &dir)?;
    Ok(dir)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn signed_archive_rejects_tampering() {
        use p256::{
            ecdsa::{SigningKey, signature::Signer},
            pkcs8::EncodePublicKey,
        };
        let key = SigningKey::from_slice(&[7u8; 32]).unwrap();
        let public = key
            .verifying_key()
            .to_public_key_der()
            .unwrap()
            .as_bytes()
            .to_vec();
        let id = key_id(&public);
        let signed = Signed {
            id: Sha256::digest(&public)[..16].to_vec(),
        }
        .encode_to_vec();
        let archive = b"PK signed archive fixture";
        let mut message = b"CRX3 SignedData\0".to_vec();
        message.extend_from_slice(&(signed.len() as u32).to_le_bytes());
        message.extend_from_slice(&signed);
        message.extend_from_slice(archive);
        let signature: Signature = key.sign(&message);
        let header = Header {
            rsa: vec![],
            ecdsa: vec![Proof {
                key: public,
                signature: signature.to_der().as_bytes().to_vec(),
            }],
            signed,
        }
        .encode_to_vec();
        let mut package = b"Cr24".to_vec();
        package.extend_from_slice(&3u32.to_le_bytes());
        package.extend_from_slice(&(header.len() as u32).to_le_bytes());
        package.extend_from_slice(&header);
        package.extend_from_slice(archive);
        assert!(verify(&package, &id).is_ok());
        *package.last_mut().unwrap() ^= 1;
        assert!(verify(&package, &id).is_err());
    }
    #[test]
    fn archive_cannot_escape_destination() {
        let cursor = Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(cursor);
        zip.start_file("../escape.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"must not be written").unwrap();
        let archive = zip.finish().unwrap().into_inner();
        let target = std::env::current_dir()
            .unwrap()
            .join("work")
            .join(format!("zip-reject-{}", uuid::Uuid::new_v4()));
        assert!(unpack(&archive, b"", &target).is_err());
        assert!(!target.exists());
    }
    #[test]
    fn rejects_bad_store_inputs() {
        assert_eq!(
            extension_id(
                "https://chromewebstore.google.com/detail/example/abcdefghijklmnopabcdefghijklmnop"
            ),
            Some("abcdefghijklmnopabcdefghijklmnop".into())
        );
        assert!(extension_id("https://evil.example/abcdefghijklmnopabcdefghijklmnop").is_none());
        assert!(extension_id("javascript:alert(1)").is_none());
        assert!(
            verify(
                b"Cr24\x03\0\0\0\xff\xff\xff\xff",
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            )
            .is_err()
        );
    }
}
