//! Notifications everywhere; tray and autostart on Windows.
use crate::App;
use std::path::Path;
use yadet_core::i18n::t;
use slint::ComponentHandle;

#[cfg(windows)]
const APP_ID: &str = "Zoro.Yadet";

pub fn notify(title: &str, body: &str, sound: bool) {
    let mut n = notify_rust::Notification::new();
    n.appname(t("یادت باشه", "Yadet")).summary(title).body(body);
    #[cfg(windows)]
    n.app_id(APP_ID);
    // Toasts are silent unless a sound is named.
    if sound {
        n.sound_name("Default");
    }
    let _ = n.show();
}

#[cfg(windows)]
mod imp {
    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, MouseButton, TrayIconBuilder, TrayIconEvent};
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "Yadet";

    /// Lets toasts carry the app's own name instead of another program's.
    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(sound: *const u8, module: *const core::ffi::c_void, flags: u32) -> i32;
    }

    thread_local! {
        /// The audio device stays open while a custom song plays.
        static SONG: std::cell::RefCell<Option<(rodio::OutputStream, rodio::Sink)>> =
            const { std::cell::RefCell::new(None) };
    }

    fn start_song(path: &Path) -> Option<(rodio::OutputStream, rodio::Sink)> {
        let file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
        let source = rodio::Decoder::new(file).ok()?;
        let (stream, handle) = rodio::OutputStream::try_default().ok()?;
        let sink = rodio::Sink::try_new(&handle).ok()?;
        sink.append(source);
        Some((stream, sink))
    }

    /// The person's own song, or the built-in jingle if there is none or it
    /// cannot be played.
    pub fn play_party(song: Option<&Path>) {
        stop_party();
        if let Some(playing) = song.and_then(start_song) {
            SONG.set(Some(playing));
            return;
        }
        static WAV: &[u8] = include_bytes!("../assets/party.wav");
        const ASYNC_MEMORY_NODEFAULT: u32 = 0x1 | 0x4 | 0x2;
        // SAFETY: with SND_MEMORY the pointer is a WAV image; it is 'static, so
        // it outlives the asynchronous playback.
        unsafe { PlaySoundW(WAV.as_ptr(), std::ptr::null(), ASYNC_MEMORY_NODEFAULT) };
    }

    pub fn stop_party() {
        SONG.set(None);
        // SAFETY: a null sound stops whatever PlaySoundW is playing.
        unsafe { PlaySoundW(std::ptr::null(), std::ptr::null(), 0) };
    }

    pub fn register() {
        let path = format!(r"Software\Classes\AppUserModelId\{APP_ID}");
        if let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(path) {
            let _ = key.set_value("DisplayName", &"Yadet");
        }
    }

    pub fn autostart_enabled() -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(RUN)
            .and_then(|k| k.get_value::<String, _>(NAME))
            .is_ok()
    }

    pub fn set_autostart(on: bool) -> Result<(), String> {
        let run = || -> std::io::Result<()> {
            let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN, KEY_SET_VALUE)?;
            if on {
                let exe = std::env::current_exe()?;
                key.set_value(NAME, &format!("\"{}\" --hidden", exe.display()))
            } else {
                match key.delete_value(NAME) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                    _ => Ok(()),
                }
            }
        };
        run().map_err(|e| format!("اجرای خودکار تنظیم نشد: {e}"))
    }

    /// A coral disc, drawn here so there is no icon file to ship.
    fn icon() -> Icon {
        let rgba = (0..32 * 32)
            .flat_map(|i| {
                let (x, y) = ((i % 32) as f32 - 15.5, (i / 32) as f32 - 15.5);
                let a = if x * x + y * y <= 225.0 { 255 } else { 0 };
                [255, 122, 112, a]
            })
            .collect();
        Icon::from_rgba(rgba, 32, 32).expect("32x32 icon")
    }

    pub fn run(ui: &App, hidden: bool) -> Result<(), Box<dyn std::error::Error>> {
        let menu = Menu::new();
        let open = MenuItem::new(t("باز کردن", "Open"), true, None);
        let quit = MenuItem::new(t("خروج", "Quit"), true, None);
        menu.append(&open)?;
        menu.append(&quit)?;
        let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
        let _tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(t("یادت باشه", "Yadet"))
            .with_icon(icon())
            .build()?;

        // Closing the window keeps reminders running in the tray.
        ui.window().on_close_requested(|| slint::CloseRequestResponse::HideWindow);
        let weak = ui.as_weak();
        let timer = slint::Timer::default();
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(200), move || {
            let mut show = false;
            while let Ok(e) = MenuEvent::receiver().try_recv() {
                if e.id == quit_id {
                    let _ = slint::quit_event_loop();
                }
                show |= e.id == open_id;
            }
            while let Ok(e) = TrayIconEvent::receiver().try_recv() {
                show |= matches!(e, TrayIconEvent::DoubleClick { button: MouseButton::Left, .. });
            }
            if let (true, Some(ui)) = (show, weak.upgrade()) {
                let _ = ui.show();
                ui.window().set_minimized(false);
            }
        });
        if !hidden {
            ui.show()?;
        }
        slint::run_event_loop_until_quit()?;
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn play_party(_song: Option<&Path>) {}

    pub fn stop_party() {}

    pub fn register() {}

    pub fn autostart_enabled() -> bool {
        false
    }

    pub fn set_autostart(_on: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn run(ui: &App, _hidden: bool) -> Result<(), Box<dyn std::error::Error>> {
        ui.run()?;
        Ok(())
    }
}

pub use imp::{autostart_enabled, play_party, register, run, set_autostart, stop_party};
