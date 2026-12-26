use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("فایل داده خرابه: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Data::default()),
            Err(e) => Err(format!("خواندن داده ناموفق: {e}")),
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
        write().map_err(|e| format!("ذخیره ناموفق: {e}"))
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
