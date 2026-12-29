//! What stays on this computer: the settings, and apart, locked by Windows for this user only, the sign-in and the key of the
//! mail kept on disk (`stash.rs`).
use crate::net;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{path::{Path, PathBuf}, sync::Mutex};

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    #[serde(rename = "indirizzo")] pub addr: String,
    /// Key of the certificate the user confirmed, only if it's self-made.
    #[serde(rename = "chiave")] pub key: Option<String>,
    #[serde(rename = "avvisi")] pub notices: bool,
    /** Those of the appointments, apart from the mail. */ #[serde(rename = "avvisi_calendario")] pub calendar_notices: bool,
    /// The system's, or one of ours (`popups.rs`), and how ours look.
    #[serde(rename = "avvisi_stile")] pub notice_style: String,
    #[serde(rename = "avvisi_gruppi")] pub notice_groups: String,
    #[serde(rename = "avvisi_secondi")] pub notice_seconds: u32,
    #[serde(rename = "avvisi_restano")] pub notice_stays: bool,
    #[serde(rename = "avvisi_righe")] pub notice_rows: u32,
    /// From the top left, in rows of three.
    #[serde(rename = "avvisi_posto")] pub notice_place: u32,
    #[serde(rename = "avvisi_aspettano")] pub notice_waits: bool,
    /// Number of the latest notification received.
    #[serde(rename = "ultimo")] pub latest: i64,
    /// Asks for Windows Hello to open the mail.
    #[serde(rename = "blocco")] pub lock: bool,
    /// The one chosen in Posta; None: the computer's.
    #[serde(rename = "lingua")] pub language: Option<String>,
    #[serde(rename = "tema")] pub theme: String,
    #[serde(rename = "tinta")] pub tint: String,
    /// The colour of Windows in place of the one chosen in Posta; off until asked for.
    #[serde(rename = "tinta_pc")] pub pc_tint: bool,
    /// Icons, spaces and texts together, in percent.
    #[serde(rename = "interfaccia")] pub interface: u32,
    /// How many lines of each message the list shows.
    #[serde(rename = "righe")] pub preview_lines: u32,
    /// The open message takes the place of the list.
    #[serde(rename = "due_colonne")] pub two_columns: bool,
    /// Size of the text of the messages, in percent.
    #[serde(rename = "scala")] pub zoom: u32,
    #[serde(rename = "menu_sotto")] pub menu_below: bool,
    #[serde(rename = "menu_largo")] pub menu_width: f32,
    #[serde(rename = "elenco_largo")] pub list_width: f32,
    #[serde(rename = "finestra")] pub window: (u32, u32),
    /// Opened by hand it fills the screen; what it does with the computer is in the start-up entry (`startup.rs`).
    #[serde(rename = "apri_grande")] pub open_large: bool,
    /// Where attachments are saved; None: Download.
    #[serde(rename = "cartella")] pub folder: Option<PathBuf>,
    /// Who draws the window: "software", the processor (the start), or "scheda", the graphics card. From the next start.
    #[serde(rename = "disegno")] pub renderer: String,
    /// What opens by itself once downloaded.
    #[serde(rename = "apri_pdf")] pub open_pdf: bool,
    #[serde(rename = "apri_documenti")] pub open_office: bool,
    #[serde(rename = "apri_programmi")] pub open_programs: bool,
    #[serde(rename = "apri_archivi")] pub open_archives: bool,
    /// "user/repo" the updates come from, if not the usual one.
    pub repo: Option<String>,
    /// 0 month, 1 week, 2 list.
    #[serde(rename = "vista_calendario")] pub calendar_view: usize,
    #[serde(rename = "ultimo_calendario")] pub latest_calendar: String,
    /// The copy of the mail kept here (`offline/`): days, megabytes, minutes between two rounds, seconds before using it, and when it was last filled.
    #[serde(rename = "copia")] pub offline: bool,
    #[serde(rename = "copia_giorni")] pub offline_days: u32,
    #[serde(rename = "copia_mb")] pub offline_mb: u32,
    #[serde(rename = "copia_minuti")] pub offline_minutes: u32,
    #[serde(rename = "copia_attesa")] pub offline_wait: u32,
    #[serde(rename = "copia_del")] pub offline_at: i64,
    /// The message left half written, kept on the server under this name.
    pub a_meta: Option<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { renderer: SOFTWARE.into(), folder: None, open_pdf: true, open_office: false, open_programs: false, open_archives: false, addr: String::new(), key: None, offline: false, offline_days: 90, offline_mb: 500, offline_minutes: 10, offline_wait: 5, offline_at: 0, notices: true, calendar_notices: true, notice_style: "sistema".into(), notice_groups: "casella".into(), notice_seconds: 8, notice_stays: false, notice_rows: 4, notice_place: 5, notice_waits: true, latest: 0, lock: false, language: None, theme: "system".into(), tint: "blue".into(), pc_tint: false, interface: 100, preview_lines: 1, two_columns: false, zoom: 100, menu_below: false, menu_width: 240.0, list_width: 400.0, window: (1280, 820), open_large: false, repo: None, calendar_view: 0, latest_calendar: String::new(), a_meta: None }
    }
}
pub const SOFTWARE: &str = "software";
pub const CARD: &str = "scheda";
impl Settings {
    /// For Slint: some 130 MB less with the processor, and as fast for a window that mostly stands still. Anything unknown: the processor.
    pub fn backend(&self) -> &'static str { if self.renderer == CARD { "winit-femtovg" } else { "winit-software" } }
    pub fn text_zoom(&self) -> f32 { (self.zoom * self.interface) as f32 / 10000.0 }
    pub fn url(&self) -> Option<reqwest::Url> { net::addr(&self.addr).ok() }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Secrets { /** "name=value" of the session cookie. */ #[serde(rename = "accesso")] sign_in: Option<String>, #[serde(rename = "scorta")] stash: Option<String>, /** For updates from a private repository. */ #[serde(rename = "gettone")] token: Option<String> }

pub struct Store { pub dir: PathBuf, i: Mutex<Settings>, s: Mutex<Secrets> }
impl Store {
    pub fn open(dir: PathBuf) -> Self {
        reserved(&dir);
        let mut i: Settings = std::fs::read(dir.join("impostazioni.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        i.key = i.key.filter(|k| net::valid_key(k));
        i.zoom = i.zoom.clamp(80, 130); i.interface = i.interface.clamp(80, 130); i.preview_lines = i.preview_lines.min(5);
        i.notice_seconds = i.notice_seconds.clamp(2, 3600); i.notice_rows = i.notice_rows.clamp(1, 20); i.notice_place = i.notice_place.min(5);
        let s = std::fs::read(dir.join("accesso")).ok().and_then(|b| reopen(&b)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Store { dir, i: Mutex::new(i), s: Mutex::new(s) }
    }
    pub fn load(&self) -> Settings { self.i.lock().unwrap().clone() }
    pub fn change(&self, f: impl FnOnce(&mut Settings)) {
        let mut i = self.i.lock().unwrap();
        f(&mut i);
        if let Ok(b) = serde_json::to_vec_pretty(&*i) { write_down(&self.dir.join("impostazioni.json"), &b) }
    }
    pub fn sign_in(&self) -> Option<String> { self.s.lock().unwrap().sign_in.clone() }
    pub fn enter(&self, a: Option<String>) { let mut s = self.s.lock().unwrap(); if s.sign_in != a { s.sign_in = a; self.save(&s) } }
    pub fn token(&self) -> Option<String> { self.s.lock().unwrap().token.clone() }
    pub fn put_token(&self, g: Option<String>) { let mut s = self.s.lock().unwrap(); s.token = g; self.save(&s) }
    /// Only if it's still the refused one: another request may have just signed in again.
    pub fn expired(&self, previous: &str) { let mut s = self.s.lock().unwrap(); if s.sign_in.as_deref() == Some(previous) { s.sign_in = None; self.save(&s) } }
    /// The key of the mail kept on disk; made the first time.
    pub fn stash_key(&self) -> [u8; 32] {
        let mut s = self.s.lock().unwrap();
        if let Some(k) = s.stash.as_ref().and_then(|k| STANDARD.decode(k).ok()).and_then(|k| k.try_into().ok()) { return k }
        let mut k = [0u8; 32];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut k).expect("numeri a caso");
        s.stash = Some(STANDARD.encode(k));
        self.save(&s);
        k
    }
    fn save(&self, s: &Secrets) { if let Some(b) = serde_json::to_vec(s).ok().and_then(|b| close(&b)) { write_down(&self.dir.join("accesso"), &b) } }
}

/// Another file first, then the swap: an interruption doesn't leave half a file.
pub fn write_down(f: &Path, b: &[u8]) {
    let newer = f.with_extension("nuovo");
    let r = std::fs::write(&newer, b).and_then(|()| { only_mine(&newer, 0o600); std::fs::rename(&newer, f) });
    if let Err(e) = r { eprintln!("{}: {e}", f.display()) }
}
pub fn reserved(d: &Path) { let _ = std::fs::create_dir_all(d); only_mine(d, 0o700); }
#[cfg(unix)]
fn only_mine(f: &Path, m: u32) { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(f, std::fs::Permissions::from_mode(m)); }
#[cfg(not(unix))]
fn only_mine(_: &Path, _: u32) {}

/// Windows locks it for this user of this computer. On Linux the file is readable by the user alone.
#[cfg(windows)]
fn dpapi(b: &[u8], closes: bool) -> Option<Vec<u8>> {
    use windows::Win32::{Foundation::{HLOCAL, LocalFree}, Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData}};
    let inner = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut outside = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if closes { CryptProtectData(&inner, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut outside) } else { CryptUnprotectData(&inner, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut outside) }.ok()?;
        let o = std::slice::from_raw_parts(outside.pbData, outside.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(outside.pbData as _)));
        Some(o)
    }
}
#[cfg(windows)]
fn close(b: &[u8]) -> Option<Vec<u8>> { dpapi(b, true) }
#[cfg(windows)]
fn reopen(b: &[u8]) -> Option<Vec<u8>> { dpapi(b, false) }
#[cfg(not(windows))]
fn close(b: &[u8]) -> Option<Vec<u8>> { Some(b.to_vec()) }
#[cfg(not(windows))]
fn reopen(b: &[u8]) -> Option<Vec<u8>> { Some(b.to_vec()) }

#[cfg(test)]
pub fn test_folder(label: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("posta-pc-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn they_stay_and_sign_in_is_apart() {
        let dir = test_folder("dati");
        let d = Store::open(dir.clone());
        d.change(|i| { i.addr = "https://posta.example.com/".into(); i.zoom = 500; i.open_large = true; i.interface = 10; i.preview_lines = 9; i.notice_seconds = 0; i.notice_place = 40 });
        d.enter(Some("__Host-posta=segreto".into()));
        let k = d.stash_key();
        let d = Store::open(dir.clone());
        assert_eq!((d.load().zoom, d.load().url().unwrap().as_str().to_string()), (130, "https://posta.example.com/".into()));
        assert!(d.load().open_large && !Settings::default().open_large);
        assert_eq!((Settings::default().backend(), Settings { renderer: CARD.into(), ..Default::default() }.backend(), Settings { renderer: "altro".into(), ..Default::default() }.backend()), ("winit-software", "winit-femtovg", "winit-software"));
        assert_eq!((d.load().interface, d.load().preview_lines, d.load().text_zoom(), d.load().pc_tint), (80, 5, 1.04, false));
        assert_eq!((d.load().notice_seconds, d.load().notice_place, d.load().notice_style.as_str()), (2, 5, "sistema"));
        assert_eq!((d.sign_in().as_deref(), d.stash_key()), (Some("__Host-posta=segreto"), k));
        assert!(!std::fs::read_to_string(dir.join("impostazioni.json")).unwrap().contains("segreto"));
        d.expired("altro"); assert!(d.sign_in().is_some());
        d.expired("__Host-posta=segreto"); assert!(d.sign_in().is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn unreadable_on_windows() { let c = close(b"segreto").unwrap(); assert!(!c.windows(7).any(|w| w == b"segreto")); assert_eq!(reopen(&c).unwrap(), b"segreto"); assert!(reopen(b"altro").is_none()) }
}
