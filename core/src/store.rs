use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::i18n::t;
use crate::model::{Data, Person};

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        Store { path: dir.as_ref().join("data.json") }
    }

    fn load(&self) -> Result<Data, String> {
        match fs::read(&self.path) {
            // A damaged file is an error, never silently replaced by an empty list.
            Ok(bytes) => {
                let data: Data = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("{}: {e}", t("فایل داده خرابه", "The data file is damaged")))?;
                crate::i18n::set_lang(&data.ui.lang);
                Ok(data)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Data::default()),
            Err(e) => Err(format!("{}: {e}", t("خواندن داده ناموفق", "Could not read data"))),
        }
    }

    fn save(&self, data: &Data) -> Result<(), String> {
        let write = || -> std::io::Result<()> {
            if let Some(dir) = self.path.parent() {
                fs::create_dir_all(dir)?;
            }
            let tmp = self.path.with_extension("tmp");
            let mut f = fs::File::create(&tmp)?;
            f.write_all(&serde_json::to_vec_pretty(data)?)?;
            f.sync_all()?;
            fs::rename(&tmp, &self.path)
        };
        write().map_err(|e| format!("{}: {e}", t("ذخیره ناموفق", "Could not save")))
    }

    pub fn sounds_dir(&self) -> PathBuf {
        self.path.with_file_name("sounds")
    }

    /// The custom song of one person, if the file is still there.
    pub fn sound_path(&self, id: &str) -> Option<PathBuf> {
        let name = self.read().ok()?.sounds.remove(id)?;
        Some(self.sounds_dir().join(name)).filter(|p| p.is_file())
    }

    pub fn read(&self) -> Result<Data, String> {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        self.load()
    }

    pub fn update<T>(&self, f: impl FnOnce(&mut Data) -> T) -> Result<T, String> {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut data = self.load()?;
        let out = f(&mut data);
        self.save(&data)?;
        crate::i18n::set_lang(&data.ui.lang);
        Ok(out)
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("system randomness");
    b
}

/// Adds or updates a person, assigning an id to new ones.
pub fn upsert(data: &mut Data, mut p: Person) -> Result<(), String> {
    p.name = p.name.trim().to_string();
    p.validate()?;
    if p.id.is_empty() {
        p.id = random_bytes::<12>().iter().map(|b| format!("{b:02x}")).collect();
    }
    p.updated_at = now_ms();
    p.deleted = false;
    match data.people.iter_mut().find(|x| x.id == p.id) {
        Some(x) => *x = p,
        None => data.people.push(p),
    }
    Ok(())
}

pub fn delete(data: &mut Data, id: &str) {
    if let Some(p) = data.people.iter_mut().find(|p| p.id == id) {
        *p = Person { id: p.id.clone(), deleted: true, updated_at: now_ms(), ..Person::default() };
    }
}

/// Last write wins, per person.
pub fn merge(mine: &mut Vec<Person>, theirs: Vec<Person>) {
    for t in theirs {
        match mine.iter_mut().find(|m| m.id == t.id) {
            Some(m) if t.updated_at > m.updated_at => *m = t,
            Some(_) => {}
            None => {
                if t.deleted || t.validate().is_ok() {
                    mine.push(t)
                }
            }
        }
    }
}

pub const SOUND_TYPES: [&str; 6] = ["mp3", "wav", "ogg", "m4a", "aac", "flac"];
const MAX_SOUND: usize = 15 * 1024 * 1024;

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Copies a song into the app's folder and links it to the person.
pub fn save_sound(store: &Store, id: &str, ext: &str, bytes: &[u8]) -> Result<(), String> {
    let ext = ext.to_ascii_lowercase();
    // The id becomes part of a file name, and may come from a synced peer.
    if !valid_id(id) || !SOUND_TYPES.contains(&ext.as_str()) {
        return Err(t("این نوع فایل صوتی پشتیبانی نمی‌شه", "This audio format is not supported").into());
    }
    if bytes.len() > MAX_SOUND {
        return Err(t("فایل صوتی باید کمتر از ۱۵ مگابایت باشه", "The audio file must be under 15 MB").into());
    }
    remove_sound(store, id)?;
    let name = format!("{id}.{ext}");
    std::fs::create_dir_all(store.sounds_dir())
        .and_then(|_| std::fs::write(store.sounds_dir().join(&name), bytes))
        .map_err(|e| format!("{}: {e}", t("ذخیره‌ی صدا ناموفق", "Could not save the audio")))?;
    store.update(|d| {
        d.sounds.insert(id.to_string(), name);
    })
}

pub fn set_sound(store: &Store, id: &str, source: &str) -> Result<(), String> {
    let source = Path::new(source);
    let ext = source.extension().and_then(|e| e.to_str()).unwrap_or_default();
    let fail = || t("فایل صوتی خونده نشد", "Could not read the audio file").to_string();
    if std::fs::metadata(source).map_err(|_| fail())?.len() > MAX_SOUND as u64 {
        return Err(t("فایل صوتی باید کمتر از ۱۵ مگابایت باشه", "The audio file must be under 15 MB").into());
    }
    save_sound(store, id, ext, &std::fs::read(source).map_err(|_| fail())?)
}

pub fn remove_sound(store: &Store, id: &str) -> Result<(), String> {
    if let Some(name) = store.update(|d| d.sounds.remove(id))? {
        let _ = std::fs::remove_file(store.sounds_dir().join(name));
    }
    Ok(())
}
