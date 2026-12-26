#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::io::Read;
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::time::Duration;

use chrono::{Local, NaiveDate, NaiveDateTime};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use yadet_core::model::{Calendar, Data, Person, Settings, Sms, Telegram};
use yadet_core::reminder::{self, fa, GREGORIAN_MONTHS, JALALI_MONTHS};
use yadet_core::store::{self, Store};
use yadet_core::{api, jalali, notify, sync};

mod platform;

slint::include_modules!();

const OFFSETS: [u32; 6] = [30, 14, 7, 3, 1, 0];
const INSTANCE_PORT: u16 = 47812;

fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

fn today() -> NaiveDate {
    now().date()
}

fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("YADET_DIR") {
        return dir.into();
    }
    if let Ok(dir) = std::env::var("APPDATA") {
        return PathBuf::from(dir).join("Yadet");
    }
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into())).join(".local/share/yadet")
}

/// Accepts Persian and Arabic digits as well as Latin ones.
fn latin(s: &str) -> String {
    s.trim()
        .chars()
        .map(|c| match c {
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            _ => c,
        })
        .collect()
}

fn number<T: std::str::FromStr>(s: &str, empty: T) -> Result<T, String> {
    let s = latin(s);
    if s.is_empty() {
        return Ok(empty);
    }
    s.parse().map_err(|_| format!("عدد نامعتبر: {s}"))
}

/// Shows the address other devices on the LAN would use. Nothing is sent.
fn local_ip() -> String {
    UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| {
            s.connect("192.168.1.1:9")?;
            s.local_addr()
        })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "نامشخص".into())
}

fn set_months(ui: &App, gregorian: bool) {
    let names = if gregorian { GREGORIAN_MONTHS } else { JALALI_MONTHS };
    let model: Vec<SharedString> = names.iter().map(|&m| m.into()).collect();
    ui.set_months(ModelRc::new(VecModel::from(model)));
}

fn refresh(ui: &App, store: &Store) {
    let data = match store.read() {
        Ok(d) => d,
        Err(e) => return ui.set_status(e.into()),
    };
    let friends: Vec<Friend> = reminder::upcoming(&data, today())
        .into_iter()
        .map(|u| Friend {
            initial: u.person.name.chars().take(1).collect::<String>().into(),
            id: u.person.id.into(),
            name: u.person.name.into(),
            subtitle: u.subtitle.into(),
            countdown: u.countdown.into(),
            today: u.days_left == 0,
            soon: u.days_left <= 7,
            acked: u.acked,
        })
        .collect();
    ui.set_friends(ModelRc::new(VecModel::from(friends)));
    ui.set_today(reminder::today_label(today()).into());
}

fn load_settings(ui: &App, data: &Data) {
    let s = &data.settings;
    let offsets: Vec<bool> = OFFSETS.iter().map(|o| s.offsets.contains(o)).collect();
    ui.set_offsets(ModelRc::new(VecModel::from(offsets)));
    ui.set_time(format!("{:02}:{:02}", s.hour, s.minute).into());
    ui.set_nag(fa(s.nag_hours).into());
    ui.set_tg_on(s.telegram.enabled);
    ui.set_tg_token(s.telegram.token.as_str().into());
    ui.set_tg_chat(s.telegram.chat_id.as_str().into());
    ui.set_tg_proxy(s.telegram.proxy.as_str().into());
    ui.set_sms_on(s.sms.enabled);
    ui.set_sms_post(s.sms.post);
    ui.set_sms_url(s.sms.url.as_str().into());
    ui.set_sms_headers(s.sms.headers.as_str().into());
    ui.set_sms_body(s.sms.body.as_str().into());
    ui.set_sms_to(s.sms.to.as_str().into());
}

fn telegram_form(ui: &App) -> Telegram {
    Telegram {
        enabled: ui.get_tg_on(),
        token: ui.get_tg_token().trim().to_string(),
        chat_id: latin(&ui.get_tg_chat()),
        proxy: ui.get_tg_proxy().trim().to_string(),
    }
}

fn sms_form(ui: &App) -> Sms {
    Sms {
        enabled: ui.get_sms_on(),
        post: ui.get_sms_post(),
        url: ui.get_sms_url().trim().to_string(),
        headers: ui.get_sms_headers().to_string(),
        body: ui.get_sms_body().to_string(),
        to: latin(&ui.get_sms_to()),
    }
}

fn settings_form(ui: &App) -> Result<Settings, String> {
    use slint::Model;
    let flags = ui.get_offsets();
    let time = latin(&ui.get_time());
    let (h, m) = time.split_once(':').ok_or("ساعت رو مثل 09:00 وارد کن")?;
    let (hour, minute) = (number::<u32>(h, 99)?, number::<u32>(m, 99)?);
    if hour > 23 || minute > 59 {
        return Err("ساعت نامعتبره".into());
    }
    Ok(Settings {
        offsets: OFFSETS.iter().enumerate().filter(|(i, _)| flags.row_data(*i) == Some(true)).map(|(_, &o)| o).collect(),
        hour,
        minute,
        nag_hours: number(&ui.get_nag(), 0)?,
        telegram: telegram_form(ui),
        sms: sms_form(ui),
    })
}

fn person_form(ui: &App) -> Result<Person, String> {
    Ok(Person {
        id: ui.get_p_id().to_string(),
        name: ui.get_p_name().to_string(),
        calendar: if ui.get_p_gregorian() { Calendar::Gregorian } else { Calendar::Jalali },
        month: ui.get_p_month() as u32,
        day: number(&ui.get_p_day(), 0)?,
        year: number(&ui.get_p_year(), 0)?,
        note: ui.get_p_note().to_string(),
        ..Person::default()
    })
}

fn fill_form(ui: &App, p: &Person) {
    let blank = |n: i64| if n == 0 { String::new() } else { fa(n) };
    let gregorian = p.calendar == Calendar::Gregorian;
    ui.set_p_id(p.id.as_str().into());
    ui.set_p_name(p.name.as_str().into());
    ui.set_p_day(blank(p.day as i64).into());
    ui.set_p_month(p.month.max(1) as i32);
    ui.set_p_year(blank(p.year as i64).into());
    ui.set_p_note(p.note.as_str().into());
    ui.set_p_gregorian(gregorian);
    set_months(ui, gregorian);
    ui.set_page(1);
}

/// Runs a network call off the UI thread and reports the outcome.
fn in_background<T: Send + 'static>(
    ui: &App,
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
    done: impl FnOnce(&App, T) + Send + 'static,
) {
    ui.set_status("در حال ارسال…".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result = job();
        let _ = weak.upgrade_in_event_loop(move |ui| match result {
            Ok(v) => done(&ui, v),
            Err(e) => ui.set_status(e.into()),
        });
    });
}

fn wire(ui: &App, store: &Store) {
    macro_rules! on {
        ($method:ident, |$ui:ident, $store:ident $(, $arg:ident)*| $body:block) => {{
            let weak = ui.as_weak();
            let $store = store.clone();
            ui.$method(move |$($arg),*| {
                if let Some($ui) = weak.upgrade() $body
            });
        }};
    }
    on!(on_new_person, |ui, _store| {
        let month = jalali::from_gregorian(today()).1;
        fill_form(&ui, &Person { month, ..Person::default() });
    });
    on!(on_edit, |ui, store, id| {
        if let Ok(d) = store.read() {
            if let Some(p) = d.people.iter().find(|p| p.id == id.as_str()) {
                fill_form(&ui, p);
            }
        }
    });
    on!(on_set_calendar, |ui, _store, gregorian| {
        if gregorian != ui.get_p_gregorian() {
            // A date typed for one calendar means nothing in the other.
            ui.set_p_day("".into());
            ui.set_p_year("".into());
            ui.set_p_gregorian(gregorian);
            set_months(&ui, gregorian);
        }
    });
    on!(on_save_person, |ui, store| {
        let result = person_form(&ui).and_then(|p| store.update(|d| store::upsert(d, p))?);
        match result {
            Ok(()) => {
                ui.set_status("ذخیره شد".into());
                ui.set_page(0);
                refresh(&ui, &store);
            }
            Err(e) => ui.set_status(e.into()),
        }
    });
    on!(on_remove, |ui, store, id| {
        if let Err(e) = store.update(|d| store::delete(d, &id)) {
            ui.set_status(e.into());
        }
        refresh(&ui, &store);
    });
    on!(on_ack, |ui, store, id| {
        if let Err(e) = store.update(|d| reminder::acknowledge(d, &id, today())) {
            ui.set_status(e.into());
        }
        refresh(&ui, &store);
    });
    on!(on_save_settings, |ui, store| {
        let result = settings_form(&ui)
            .and_then(|s| store.update(|d| d.settings = s))
            .and_then(|_| platform::set_autostart(ui.get_autostart()));
        ui.set_status(match result {
            Ok(()) => "تنظیمات ذخیره شد".into(),
            Err(e) => e.into(),
        });
    });
    on!(on_test_telegram, |ui, _store| {
        let t = telegram_form(&ui);
        in_background(&ui, move || notify::send_telegram(&t, "✅ پیام آزمایشی از «یادت باشه»"),
            |ui, _| ui.set_status("پیام رفت ✅".into()));
    });
    on!(on_find_chat, |ui, _store| {
        let t = telegram_form(&ui);
        in_background(&ui, move || notify::find_chat_id(&t), |ui, id| {
            ui.set_tg_chat(id.into());
            ui.set_status("پیدا شد؛ ذخیره‌ی تنظیمات رو بزن".into());
        });
    });
    on!(on_test_sms, |ui, _store| {
        let s = sms_form(&ui);
        in_background(&ui, move || notify::send_sms(&s, "✅ پیام آزمایشی از «یادت باشه»"),
            |ui, _| ui.set_status("پنل درخواست رو قبول کرد؛ گوشیت رو چک کن".into()));
    });
    on!(on_preset_kavenegar, |ui, _store| {
        ui.set_sms_post(false);
        ui.set_sms_url("https://api.kavenegar.com/v1/API_KEY/sms/send.json?receptor={to}&message={message}".into());
        ui.set_status("به جای API_KEY کلید پنلت رو بذار".into());
    });
    on!(on_renew_code, |ui, store| {
        let code = sync::new_code();
        match store.update(|d| d.sync.code = code.clone()) {
            Ok(()) => {
                ui.set_code(code.into());
                ui.set_status("کد عوض شد؛ توی گوشی هم عوضش کن".into());
            }
            Err(e) => ui.set_status(e.into()),
        }
    });
}

/// Every 30 seconds: show due notifications and send due messages.
fn start_scheduler(store: Store, weak: slint::Weak<App>) {
    std::thread::spawn(move || {
        let mut tick = 0u32;
        loop {
            if let Ok(list) = api::take_local(&store, now()) {
                for r in list {
                    platform::notify(&r.title, &r.body);
                }
            }
            // Failed sends are retried every 5 minutes, not every tick.
            let errors = if tick % 10 == 0 { api::send_remote(&store, now()).unwrap_or_default() } else { Vec::new() };
            tick = tick.wrapping_add(1);
            let s = store.clone();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                if let Some(e) = errors.first() {
                    ui.set_status(e.as_str().into());
                }
                refresh(&ui, &s);
            });
            std::thread::sleep(Duration::from_secs(30));
        }
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A second launch just asks the running one to show its window.
    let instance = match TcpListener::bind(("127.0.0.1", INSTANCE_PORT)) {
        Ok(l) => l,
        Err(_) => {
            let _ = TcpStream::connect(("127.0.0.1", INSTANCE_PORT));
            return Ok(());
        }
    };
    let store = Store::new(data_dir());
    // The software renderer needs no GPU context, which keeps memory low.
    if std::env::var_os("SLINT_BACKEND").is_none() {
        slint::BackendSelector::new().renderer_name("software".into()).select()?;
    }
    platform::register();
    let ui = App::new()?;
    let code = store.update(|d| {
        if d.sync.code.is_empty() {
            d.sync.code = sync::new_code();
        }
        d.sync.code.clone()
    });
    match (code, store.read()) {
        (Ok(code), Ok(data)) => {
            ui.set_code(code.into());
            load_settings(&ui, &data);
        }
        (Err(e), _) | (_, Err(e)) => ui.set_status(e.into()),
    }
    ui.set_address(local_ip().into());
    ui.set_autostart(platform::autostart_enabled());
    set_months(&ui, false);
    wire(&ui, &store);
    refresh(&ui, &store);

    let weak = ui.as_weak();
    let s = store.clone();
    let changed = weak.clone();
    if sync::serve(store.clone(), move || {
        let s = s.clone();
        let _ = changed.upgrade_in_event_loop(move |ui| {
            refresh(&ui, &s);
            ui.set_status("با گوشی همگام شد ✅".into());
        });
    })
    .is_err()
    {
        ui.set_status("پورت همگام‌سازی اشغاله".into());
    }

    let show = weak.clone();
    std::thread::spawn(move || {
        for mut s in instance.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
            let _ = s.read(&mut [0u8; 1]);
            let _ = show.upgrade_in_event_loop(|ui| {
                let _ = ui.show();
                ui.window().set_minimized(false);
            });
        }
    });
    start_scheduler(store, weak.clone());
    platform::run(&ui, std::env::args().any(|a| a == "--hidden"))
}
