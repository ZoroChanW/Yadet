//! File dialogs. Development builds elsewhere take paths from the environment.
use std::path::PathBuf;

#[cfg(windows)]
mod imp {
    use super::*;
    use yadet_core::i18n::t;
    use yadet_core::store::SOUND_TYPES;

    fn dialog(kind: &str, types: &[&str]) -> rfd::FileDialog {
        rfd::FileDialog::new().add_filter(kind, types)
    }

    pub fn open_song() -> Option<PathBuf> {
        dialog(t("آهنگ", "Audio"), &SOUND_TYPES).pick_file()
    }

    pub fn open_backup() -> Option<PathBuf> {
        dialog(t("بکاپ", "Backup"), &["yadet"]).pick_file()
    }

    pub fn save_backup() -> Option<PathBuf> {
        dialog(t("بکاپ", "Backup"), &["yadet"]).set_file_name("backup.yadet").save_file()
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    fn env(name: &str) -> Option<PathBuf> {
        std::env::var_os(name).map(PathBuf::from)
    }

    pub fn open_song() -> Option<PathBuf> {
        env("YADET_SONG")
    }

    pub fn open_backup() -> Option<PathBuf> {
        env("YADET_BACKUP")
    }

    pub fn save_backup() -> Option<PathBuf> {
        env("YADET_BACKUP")
    }
}

pub use imp::{open_backup, open_song, save_backup};
