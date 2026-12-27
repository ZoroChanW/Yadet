//! Wi-Fi sync. The desktop serves; the phone finds it by UDP broadcast and
//! exchanges the people list, encrypted with the pairing code. Settings and
//! secrets never leave their device.
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::Duration;

use chacha20poly1305::aead::Aead;
use chacha20poly1305::{ChaCha20Poly1305, KeyInit, Nonce};
use sha2::{Digest, Sha256};

use crate::i18n::t;
use crate::model::Person;
use crate::store::{merge, random_bytes, Store};

pub const TCP_PORT: u16 = 47810;
pub const UDP_PORT: u16 = 47811;
/// Room for a few thousand people with photos.
const MAX_FRAME: u32 = 64 * 1024 * 1024;
const ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// 16 characters, 80 bits.
pub fn new_code() -> String {
    let raw = random_bytes::<16>();
    let chars: Vec<char> = raw.iter().map(|b| ALPHABET[(*b % 32) as usize] as char).collect();
    chars.chunks(4).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}

fn normalize(code: &str) -> String {
    code.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

fn hash(label: &str, code: &str) -> [u8; 32] {
    Sha256::digest(format!("{label}:{}", normalize(code)).as_bytes()).into()
}

fn write_frame(s: &mut TcpStream, code: &str, dir: u8, people: &[Person]) -> Result<(), String> {
    let cipher = ChaCha20Poly1305::new(&hash("yadet-key", code).into());
    let nonce = random_bytes::<12>();
    let mut plain = vec![dir];
    serde_json::to_writer(&mut plain, people).map_err(|e| e.to_string())?;
    let sealed = cipher
        .encrypt(Nonce::from_slice(&nonce), plain.as_slice())
        .map_err(|_| t("رمزنگاری ناموفق", "Encryption failed").to_string())?;
    let len = (sealed.len() + 12) as u32;
    s.write_all(&len.to_be_bytes())
        .and_then(|_| s.write_all(&nonce))
        .and_then(|_| s.write_all(&sealed))
        .map_err(|_| t("ارسال قطع شد", "Sending was interrupted").to_string())
}

fn read_frame(s: &mut TcpStream, code: &str, dir: u8) -> Result<Vec<Person>, String> {
    let lost = |_| t("ارتباط قطع شد (کد اتصال رو چک کن)", "Connection lost (check the pairing code)").to_string();
    let mut len = [0u8; 4];
    s.read_exact(&mut len).map_err(lost)?;
    let len = u32::from_be_bytes(len);
    if !(12..=MAX_FRAME).contains(&len) {
        return Err(t("داده‌ی نامعتبر", "Invalid data").into());
    }
    let mut buf = vec![0u8; len as usize];
    s.read_exact(&mut buf).map_err(lost)?;
    let cipher = ChaCha20Poly1305::new(&hash("yadet-key", code).into());
    let plain = cipher
        .decrypt(Nonce::from_slice(&buf[..12]), &buf[12..])
        .map_err(|_| t("کد اتصال یکی نیست", "The pairing codes differ").to_string())?;
    match plain.split_first() {
        Some((&d, json)) if d == dir => serde_json::from_slice(json).map_err(|e| e.to_string()),
        _ => Err(t("داده‌ی نامعتبر", "Invalid data").into()),
    }
}

fn timeouts(s: &TcpStream) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
}

/// Handles one phone connection.
pub fn serve_one(mut s: TcpStream, store: &Store) -> Result<(), String> {
    timeouts(&s);
    let code = store.read()?.sync.code;
    if code.is_empty() {
        return Err("sync disabled".into());
    }
    let theirs = read_frame(&mut s, &code, b'C')?;
    let all = store.update(|d| {
        merge(&mut d.people, theirs);
        d.people.clone()
    })?;
    write_frame(&mut s, &code, b'S', &all)
}

/// Starts the desktop listeners in background threads.
pub fn serve(store: Store, on_change: impl Fn() + Send + 'static) -> Result<(), String> {
    let tcp = TcpListener::bind(("0.0.0.0", TCP_PORT)).map_err(|e| e.to_string())?;
    let udp = UdpSocket::bind(("0.0.0.0", UDP_PORT)).map_err(|e| e.to_string())?;
    let finder = store.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 64];
        loop {
            let Ok((n, from)) = udp.recv_from(&mut buf) else {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            };
            let Ok(data) = finder.read() else { continue };
            let tag = hash("yadet-find", &data.sync.code);
            if !data.sync.code.is_empty() && buf[..n] == [b"YQ", &tag[..8]].concat()[..] {
                let _ = udp.send_to(&[b"YA", &tag[..8]].concat(), from);
            }
        }
    });
    std::thread::spawn(move || {
        // One connection at a time is plenty for a personal device.
        for s in tcp.incoming().flatten() {
            if serve_one(s, &store).is_ok() {
                on_change();
            }
        }
    });
    Ok(())
}

pub fn discover(code: &str) -> Option<IpAddr> {
    let udp = UdpSocket::bind("0.0.0.0:0").ok()?;
    udp.set_broadcast(true).ok()?;
    udp.set_read_timeout(Some(Duration::from_millis(1500))).ok()?;
    let tag = hash("yadet-find", code);
    udp.send_to(&[b"YQ", &tag[..8]].concat(), ("255.255.255.255", UDP_PORT)).ok()?;
    let want = [b"YA", &tag[..8]].concat();
    let mut buf = [0u8; 64];
    let (n, from) = udp.recv_from(&mut buf).ok()?;
    (buf[..n] == want[..]).then(|| from.ip())
}

pub fn exchange(store: &Store, code: &str, addr: SocketAddr) -> Result<(), String> {
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(4))
        .map_err(|_| t("به پی‌سی وصل نشد", "Could not connect to the PC").to_string())?;
    timeouts(&s);
    write_frame(&mut s, code, b'C', &store.read()?.people)?;
    let theirs = read_frame(&mut s, code, b'S')?;
    store.update(|d| merge(&mut d.people, theirs))
}

/// Phone side. `host` may be empty to rely on discovery.
pub fn sync_now(store: &Store, code: &str, host: &str) -> Result<(), String> {
    if normalize(code).len() < 16 {
        return Err(t("کد اتصال کامل نیست", "The pairing code is incomplete").into());
    }
    let last = store.read()?.sync.host;
    let host = host.trim();
    let ip = if !host.is_empty() {
        host.to_string()
    } else if let Some(ip) = discover(code) {
        ip.to_string()
    } else if !last.is_empty() {
        last
    } else {
        return Err(t("پی‌سی پیدا نشد؛ آدرس IP رو دستی وارد کن", "PC not found; enter its IP address").into());
    };
    let addr = (ip.as_str(), TCP_PORT)
        .to_socket_addrs()
        .ok()
        .and_then(|mut a| a.next())
        .ok_or(t("آدرس نامعتبره", "Invalid address"))?;
    exchange(store, code, addr)?;
    store.update(|d| {
        d.sync.code = code.to_string();
        d.sync.host = ip.clone();
    })
}
