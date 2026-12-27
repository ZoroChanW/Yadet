//! A password-protected file holding everything needed to set up again:
//! people, settings and the custom birthday songs.
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chacha20poly1305::aead::Aead;
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::i18n::t;
use crate::model::{Data, Person, Settings};
use crate::store::{self, merge, random_bytes, Store};

const MAGIC: &[u8] = b"YADETBK1";
const ROUNDS: u32 = 200_000;
pub const MAX_BACKUP: u64 = 200 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Song {
    person: String,
    ext: String,
    data: String,
}

#[derive(Serialize, Deserialize)]
struct Content {
    people: Vec<Person>,
    settings: Settings,
    songs: Vec<Song>,
}

fn cipher(password: &str, salt: &[u8]) -> ChaCha20Poly1305 {
    let mut key = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, ROUNDS, &mut key);
    ChaCha20Poly1305::new(&key.into())
}

fn check(password: &str) -> Result<(), String> {
    if password.chars().count() < 6 {
        return Err(t("رمز بکاپ حداقل ۶ حرف باشه", "The backup password needs at least 6 characters").into());
    }
    Ok(())
}

pub fn export(store: &Store, password: &str, path: &str) -> Result<(), String> {
    check(password)?;
    let data: Data = store.read()?;
    let songs = data
        .sounds
        .iter()
        .filter_map(|(person, name)| {
            let bytes = std::fs::read(store.sounds_dir().join(name)).ok()?;
            let ext = name.rsplit('.').next()?.to_string();
            Some(Song { person: person.clone(), ext, data: STANDARD.encode(bytes) })
        })
        .collect();
    let content = Content { people: data.people, settings: data.settings, songs };
    let plain = serde_json::to_vec(&content).map_err(|e| e.to_string())?;
    let salt = random_bytes::<16>();
    let nonce = random_bytes::<12>();
    let sealed = cipher(password, &salt)
        .encrypt(Nonce::from_slice(&nonce), plain.as_slice())
        .map_err(|_| t("رمزنگاری ناموفق", "Encryption failed").to_string())?;
    let file = [MAGIC, &salt, &nonce, &sealed].concat();
    std::fs::write(path, file)
        .map_err(|e| format!("{}: {e}", t("ذخیره‌ی بکاپ ناموفق", "Could not save the backup")))
}

/// Merges people (newer edit wins), then restores settings and songs.
pub fn import(store: &Store, password: &str, path: &str) -> Result<usize, String> {
    check(password)?;
    let bad = || t("این فایل بکاپ نیست", "This is not a backup file").to_string();
    let size = std::fs::metadata(path).map_err(|_| bad())?.len();
    if size > MAX_BACKUP {
        return Err(bad());
    }
    let file = std::fs::read(path).map_err(|_| bad())?;
    let rest = file.strip_prefix(MAGIC).filter(|r| r.len() > 28).ok_or_else(bad)?;
    let plain = cipher(password, &rest[..16])
        .decrypt(Nonce::from_slice(&rest[16..28]), &rest[28..])
        .map_err(|_| t("رمز اشتباهه یا فایل خرابه", "Wrong password or damaged file").to_string())?;
    let content: Content = serde_json::from_slice(&plain).map_err(|_| bad())?;
    let count = content.people.iter().filter(|p| !p.deleted).count();
    store.update(|d| {
        merge(&mut d.people, content.people);
        d.settings = content.settings;
    })?;
    for song in content.songs {
        if let Ok(bytes) = STANDARD.decode(song.data) {
            // A single bad song must not undo the rest of the restore.
            let _ = store::save_sound(store, &song.person, &song.ext, &bytes);
        }
    }
    Ok(count)
}
