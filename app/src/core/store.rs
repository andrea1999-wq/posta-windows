//! What stays on this computer: the settings, and apart the sign-in and the key of the mail kept on disk (`stash.rs`). Those are
//! locked: by Windows for this user only, on Linux with a key that stays in the system's keyring (`keyring.rs`).
use crate::{
    net,
    way::{KINDS, Way},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    #[serde(rename = "indirizzo")]
    pub addr: String,
    /// Key of the certificate the user confirmed, only if it's self-made.
    #[serde(rename = "chiave")]
    pub key: Option<String>,
    /// The way to the server (`way.rs`): one of its `KINDS`. The password and the file are apart, with the sign-in.
    pub via: String,
    #[serde(rename = "via_indirizzo")]
    pub via_host: String,
    #[serde(rename = "via_porta")]
    pub via_port: u16,
    #[serde(rename = "via_nome")]
    pub via_user: String,
    #[serde(rename = "via_o_diretto")]
    pub via_or_straight: bool,
    #[serde(rename = "avvisi")]
    pub notices: bool,
    /** Those of the appointments, apart from the mail. */
    #[serde(rename = "avvisi_calendario")]
    pub calendar_notices: bool,
    /// The system's, or one of ours (`popups.rs`), and how ours look.
    #[serde(rename = "avvisi_stile")]
    pub notice_style: String,
    #[serde(rename = "avvisi_gruppi")]
    pub notice_groups: String,
    #[serde(rename = "avvisi_secondi")]
    pub notice_seconds: u32,
    #[serde(rename = "avvisi_restano")]
    pub notice_stays: bool,
    #[serde(rename = "avvisi_righe")]
    pub notice_rows: u32,
    /// From the top left, in rows of three.
    #[serde(rename = "avvisi_posto")]
    pub notice_place: u32,
    #[serde(rename = "avvisi_aspettano")]
    pub notice_waits: bool,
    /// Number of the latest notification received.
    #[serde(rename = "ultimo")]
    pub latest: i64,
    /// Asks for Windows Hello to open the mail.
    #[serde(rename = "blocco")]
    pub lock: bool,
    /// The one chosen in Posta; None: the computer's.
    #[serde(rename = "lingua")]
    pub language: Option<String>,
    #[serde(rename = "tema")]
    pub theme: String,
    #[serde(rename = "tinta")]
    pub tint: String,
    /// The colour of Windows in place of the one chosen in Posta; off until asked for.
    #[serde(rename = "tinta_pc")]
    pub pc_tint: bool,
    /// Icons, spaces and texts together, in percent.
    #[serde(rename = "interfaccia")]
    pub interface: u32,
    /// How many lines of each message the list shows.
    #[serde(rename = "righe")]
    pub preview_lines: u32,
    /// The open message takes the place of the list.
    #[serde(rename = "due_colonne")]
    pub two_columns: bool,
    /// Size of the text of the messages, in percent.
    #[serde(rename = "scala")]
    pub zoom: u32,
    #[serde(rename = "menu_sotto")]
    pub menu_below: bool,
    #[serde(rename = "menu_largo")]
    pub menu_width: f32,
    #[serde(rename = "elenco_largo")]
    pub list_width: f32,
    #[serde(rename = "finestra")]
    pub window: (u32, u32),
    /// Opened by hand it fills the screen; what it does with the computer is in the start-up entry (`startup.rs`).
    #[serde(rename = "apri_grande")]
    pub open_large: bool,
    /// Where attachments are saved; None: Download.
    #[serde(rename = "cartella")]
    pub folder: Option<PathBuf>,
    /// Who draws the window: "scheda", the graphics card (the start), or "software", the processor. From the next start.
    #[serde(rename = "disegno")]
    pub renderer: String,
    /// What opens by itself once downloaded.
    #[serde(rename = "apri_pdf")]
    pub open_pdf: bool,
    /// A click on an attached PDF: read here, or by the program of the computer.
    #[serde(rename = "pdf_dentro")]
    pub pdf_inside: bool,
    #[serde(rename = "apri_documenti")]
    pub open_office: bool,
    #[serde(rename = "apri_programmi")]
    pub open_programs: bool,
    #[serde(rename = "apri_archivi")]
    pub open_archives: bool,
    /// "user/repo" the updates come from, if not the usual one.
    pub repo: Option<String>,
    /// 0 month, 1 week, 2 list.
    #[serde(rename = "vista_calendario")]
    pub calendar_view: usize,
    #[serde(rename = "ultimo_calendario")]
    pub latest_calendar: String,
    /// The copy of the mail kept here (`offline/`): how many megabytes it may take, and when it was last filled.
    #[serde(rename = "copia_spazio")]
    pub offline_room: u32,
    /// Up to 1.27 the room was written here even when nobody had chosen it: only read.
    #[serde(rename = "copia_mb", skip_serializing)]
    pub older_room: u32,
    #[serde(rename = "copia_del")]
    pub offline_at: i64,
    /// The message left half written, kept on the server under this name.
    #[serde(rename = "a_meta")]
    pub unfinished: Option<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            renderer: CARD.into(),
            folder: None,
            open_pdf: true,
            pdf_inside: true,
            open_office: false,
            open_programs: false,
            open_archives: false,
            addr: String::new(),
            key: None,
            via: String::new(),
            via_host: String::new(),
            via_port: 0,
            via_user: String::new(),
            via_or_straight: false,
            offline_room: ROOM,
            older_room: 0,
            offline_at: 0,
            notices: true,
            calendar_notices: true,
            notice_style: "sistema".into(),
            notice_groups: "casella".into(),
            notice_seconds: 8,
            notice_stays: false,
            notice_rows: 4,
            notice_place: 5,
            notice_waits: true,
            latest: 0,
            lock: false,
            language: None,
            theme: "system".into(),
            tint: "blue".into(),
            pc_tint: false,
            interface: 100,
            preview_lines: 1,
            two_columns: false,
            zoom: 100,
            menu_below: false,
            menu_width: WIDTHS.0,
            list_width: WIDTHS.1,
            window: (1280, 820),
            open_large: false,
            repo: None,
            calendar_view: 0,
            latest_calendar: String::new(),
            unfinished: None,
        }
    }
}
/// Of the menu and of the list, until one drags their border.
pub const WIDTHS: (f32, f32) = (240.0, 400.0);
/// Megabytes for the copy of the mail, until chosen.
pub const ROOM: u32 = 1024;
pub const SOFTWARE: &str = "software";
pub const CARD: &str = "scheda";
impl Settings {
    /// For Slint. The processor takes some 130 MB less, but draws letters only in whole sizes: at 125% they come out smaller and spaced. Anything unknown: the card.
    pub fn backend(&self) -> &'static str {
        if self.renderer == SOFTWARE { "winit-software" } else { "winit-femtovg" }
    }
    pub fn text_zoom(&self) -> f32 {
        (self.zoom * self.interface) as f32 / 10000.0
    }
    pub fn url(&self) -> Option<reqwest::Url> {
        net::server_url(&self.addr).ok()
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Secrets {
    /** "name=value" of the session cookie. */
    #[serde(rename = "accesso")]
    sign_in: Option<String>,
    #[serde(rename = "scorta")]
    stash: Option<String>,
    /** For updates from a private repository. */
    #[serde(rename = "gettone")]
    token: Option<String>,
    /** Of the proxy towards the server. */
    #[serde(rename = "via", skip_serializing_if = "Option::is_none")]
    proxy: Option<String>,
    /** The file of WireGuard or OpenVPN, with its keys, or the code of the ZeroTier network. */
    #[serde(rename = "via_file", skip_serializing_if = "Option::is_none")]
    tunnel: Option<String>,
    /** Who this computer is for ZeroTier: authorised once, it stays itself on every network. */
    #[serde(rename = "zerotier", skip_serializing_if = "Option::is_none")]
    device: Option<String>,
}

pub struct Store {
    pub dir: PathBuf,
    i: Mutex<Settings>,
    s: Arc<Mutex<Secrets>>,
    /** One writing at a time. */
    writing: Arc<Mutex<()>>,
}
impl Store {
    #[cfg(test)]
    pub fn open(dir: PathBuf) -> Self {
        Self::open_from(dir, None)
    }
    /// `older`: where versions up to 0.37 kept the settings, read only until this one has its own. The sign-in was in the page: it's asked for once.
    pub fn open_from(dir: PathBuf, older: Option<&Path>) -> Self {
        reserved(&dir);
        let read = |f: &Path| std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let mut i: Settings = read(&dir.join("impostazioni.json"))
            .or_else(|| older.and_then(|d| read(&d.join("impostazioni.json"))))
            .unwrap_or_default();
        i.key = i.key.filter(|k| net::valid_key(k));
        i.zoom = i.zoom.clamp(80, 130);
        i.interface = i.interface.clamp(80, 130);
        i.preview_lines = i.preview_lines.min(5);
        i.notice_seconds = i.notice_seconds.clamp(2, 3600);
        i.notice_rows = i.notice_rows.clamp(1, 20);
        i.notice_place = i.notice_place.min(5);
        // A room chosen in an older version stays; 500 was the one nobody had touched.
        i.offline_room = match i.older_room {
            0 | 500 => i.offline_room,
            1000 => 1024,
            2000 => 2048,
            5000 => 5120,
            n => n,
        }
        .clamp(50, 5120);
        let s = std::fs::read(dir.join("accesso"))
            .ok()
            .and_then(|b| reopen(&b))
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Store { dir, i: Mutex::new(i), s: Arc::new(Mutex::new(s)), writing: Default::default() }
    }
    /// The pages of versions up to 0.37, with their sign-in and copies: nobody reads them any more. Only after the settings are safe here.
    pub fn leave_older(&self) {
        self.change(|_| {});
        if !self.dir.join("impostazioni.json").is_file() {
            return;
        }
        for f in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if f.file_name().to_string_lossy().starts_with("web-") && f.file_type().is_ok_and(|t| t.is_dir()) {
                let _ = std::fs::remove_dir_all(f.path());
            }
        }
    }
    pub fn load(&self) -> Settings {
        self.i.lock().unwrap().clone()
    }
    pub fn change(&self, f: impl FnOnce(&mut Settings)) {
        let mut i = self.i.lock().unwrap();
        f(&mut i);
        if let Ok(b) = serde_json::to_vec_pretty(&*i) {
            write_down(&self.dir.join("impostazioni.json"), &b)
        }
    }
    pub fn sign_in(&self) -> Option<String> {
        self.s.lock().unwrap().sign_in.clone()
    }
    pub fn set_sign_in(&self, a: Option<String>) {
        {
            let mut s = self.s.lock().unwrap();
            if s.sign_in == a {
                return;
            }
            s.sign_in = a;
        }
        self.save()
    }
    pub fn way(&self) -> Way {
        let i = self.load();
        let Some(kind) = KINDS.iter().position(|k| *k == i.via).filter(|k| *k > 0) else { return Way::default() };
        let s = self.s.lock().unwrap();
        Way {
            kind,
            host: i.via_host,
            port: i.via_port,
            user: i.via_user,
            word: s.proxy.clone().unwrap_or_default(),
            file: s.tunnel.clone().unwrap_or_default(),
            or_straight: i.via_or_straight,
        }
    }
    pub fn put_way(&self, w: Way) {
        if w == self.way() {
            return;
        }
        {
            let mut s = self.s.lock().unwrap();
            s.proxy = Some(w.word).filter(|p| !p.is_empty());
            s.tunnel = Some(w.file).filter(|p| !p.is_empty());
        }
        self.save();
        self.change(|i| {
            (i.via, i.via_host, i.via_port) = (KINDS[w.kind].into(), w.host, w.port);
            (i.via_user, i.via_or_straight) = (w.user, w.or_straight)
        })
    }
    pub fn device(&self) -> Option<String> {
        self.s.lock().unwrap().device.clone()
    }
    pub fn put_device(&self, d: String) {
        if self.device().as_ref() != Some(&d) {
            self.s.lock().unwrap().device = Some(d);
            self.save()
        }
    }
    pub fn token(&self) -> Option<String> {
        self.s.lock().unwrap().token.clone()
    }
    pub fn put_token(&self, g: Option<String>) {
        self.s.lock().unwrap().token = g;
        self.save()
    }
    /// Only if it's still the refused one: another request may have just signed in again.
    pub fn expired(&self, previous: &str) {
        {
            let mut s = self.s.lock().unwrap();
            if s.sign_in.as_deref() != Some(previous) {
                return;
            }
            s.sign_in = None;
        }
        self.save()
    }
    /// The key of the mail kept on disk; made the first time. Written only next to a sign-in: at the first opening nobody is asked for
    /// the password of a keyring, and a refused one doesn't cost the sign-in that is already there.
    pub fn stash_key(&self) -> [u8; 32] {
        let mut s = self.s.lock().unwrap();
        if let Some(k) = s.stash.as_ref().and_then(|k| STANDARD.decode(k).ok()).and_then(|k| k.try_into().ok()) {
            return k;
        }
        let mut k = [0u8; 32];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut k).expect("numeri a caso");
        s.stash = Some(STANDARD.encode(k));
        let worth = s.sign_in.is_some() || s.token.is_some();
        drop(s);
        if worth {
            self.save()
        }
        k
    }
    /// The keyring may ask the user for a password: the first time it's done apart, and nobody waits for the answer.
    fn save(&self) {
        let f = self.dir.join("accesso");
        {
            let s = self.s.lock().unwrap();
            if s.sign_in.is_none() && s.token.is_none() && s.proxy.is_none() && s.tunnel.is_none() && s.device.is_none() && !f.exists() {
                return;
            }
        }
        let (s, writing) = (self.s.clone(), self.writing.clone());
        let write = move || {
            let _one = writing.lock().unwrap();
            // The key first: what is written is what is true after the answer.
            #[cfg(not(windows))]
            crate::keyring::key();
            let now = s.lock().unwrap().clone();
            if let Some(b) = serde_json::to_vec(&now).ok().and_then(|b| close(&b)) {
                write_down(&f, &b)
            }
        };
        #[cfg(not(windows))]
        if !crate::keyring::asked() {
            std::thread::spawn(write);
            return;
        }
        write()
    }
}

/// Another file first, then the swap: an interruption doesn't leave half a file.
pub fn write_down(f: &Path, b: &[u8]) {
    let newer = f.with_extension("nuovo");
    let r = std::fs::write(&newer, b).and_then(|()| {
        only_mine(&newer, 0o600);
        std::fs::rename(&newer, f)
    });
    if let Err(e) = r {
        eprintln!("{}: {e}", f.display())
    }
}
pub fn reserved(d: &Path) {
    let _ = std::fs::create_dir_all(d);
    only_mine(d, 0o700);
}
#[cfg(unix)]
fn only_mine(f: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(f, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn only_mine(_: &Path, _: u32) {}

/// Windows locks it for this user of this computer.
#[cfg(windows)]
fn dpapi(b: &[u8], closes: bool) -> Option<Vec<u8>> {
    use windows::Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    };
    let inner = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut outside = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if closes {
            CryptProtectData(&inner, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut outside)
        } else {
            CryptUnprotectData(&inner, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut outside)
        }
        .ok()?;
        let o = std::slice::from_raw_parts(outside.pbData, outside.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(outside.pbData as _)));
        Some(o)
    }
}
#[cfg(windows)]
fn close(b: &[u8]) -> Option<Vec<u8>> {
    dpapi(b, true)
}
#[cfg(windows)]
fn reopen(b: &[u8]) -> Option<Vec<u8>> {
    dpapi(b, false)
}
/// Tells a locked file from the plain ones of a computer without a keyring.
#[cfg(not(windows))]
const LOCKED: &[u8] = b"posta1";
#[cfg(not(windows))]
fn cipher(k: &[u8; 32]) -> ring::aead::LessSafeKey {
    ring::aead::LessSafeKey::new(ring::aead::UnboundKey::new(&ring::aead::AES_256_GCM, k).expect("32 byte"))
}
#[cfg(not(windows))]
fn close(b: &[u8]) -> Option<Vec<u8>> {
    match crate::keyring::key() {
        Some(k) => lock_with(k, b),
        None => plain(b),
    }
}
#[cfg(not(windows))]
fn lock_with(k: &[u8; 32], b: &[u8]) -> Option<Vec<u8>> {
    use ring::{
        aead::{Aad, Nonce},
        rand::{SecureRandom, SystemRandom},
    };
    let (mut n, mut x) = ([0u8; 12], b.to_vec());
    SystemRandom::new().fill(&mut n).ok()?;
    cipher(k).seal_in_place_append_tag(Nonce::assume_unique_for_key(n), Aad::from(LOCKED), &mut x).ok()?;
    Some([LOCKED, &n, &x].concat())
}
/// No keyring on this computer: the sign-in stays in a file only the user can read, as browsers do, but the key of the kept mail
/// is never written. The mail kept on disk then lasts until Posta closes.
#[cfg(not(windows))]
fn plain(b: &[u8]) -> Option<Vec<u8>> {
    let mut s: Secrets = serde_json::from_slice(b).ok()?;
    s.stash = None;
    serde_json::to_vec(&s).ok()
}
#[cfg(not(windows))]
fn reopen(b: &[u8]) -> Option<Vec<u8>> {
    use ring::aead::{Aad, Nonce};
    let Some(x) = b.strip_prefix(LOCKED) else { return plain(b) };
    let (n, x) = x.split_at_checked(12)?;
    let mut x = x.to_vec();
    Some(
        cipher(crate::keyring::key()?)
            .open_in_place(Nonce::try_assume_unique_for_key(n).ok()?, Aad::from(LOCKED), &mut x)
            .ok()?
            .to_vec(),
    )
}

#[cfg(test)]
pub fn test_folder(label: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("posta-app-{label}-{}", std::process::id()));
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
        d.change(|i| {
            i.addr = "https://posta.example.com/".into();
            i.zoom = 500;
            i.open_large = true;
            i.interface = 10;
            i.preview_lines = 9;
            i.notice_seconds = 0;
            i.notice_place = 40
        });
        d.set_sign_in(Some("__Host-posta=segreto".into()));
        let k = d.stash_key();
        let d = Store::open(dir.clone());
        assert_eq!(
            (d.load().zoom, d.load().url().unwrap().as_str().to_string()),
            (130, "https://posta.example.com/".into())
        );
        assert!(d.load().open_large && !Settings::default().open_large);
        assert_eq!(
            (
                Settings::default().backend(),
                Settings { renderer: SOFTWARE.into(), ..Default::default() }.backend(),
                Settings { renderer: "altro".into(), ..Default::default() }.backend()
            ),
            ("winit-femtovg", "winit-software", "winit-femtovg")
        );
        assert_eq!(
            (d.load().interface, d.load().preview_lines, d.load().text_zoom(), d.load().pc_tint),
            (80, 5, 1.04, false)
        );
        assert_eq!((d.load().notice_seconds, d.load().notice_place, d.load().notice_style.as_str()), (2, 5, "sistema"));
        assert_eq!((d.sign_in().as_deref(), d.stash_key()), (Some("__Host-posta=segreto"), k));
        assert!(!std::fs::read_to_string(dir.join("impostazioni.json")).unwrap().contains("segreto"));
        d.expired("altro");
        assert!(d.sign_in().is_some());
        d.expired("__Host-posta=segreto");
        assert!(d.sign_in().is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn settings_of_the_older_app() {
        let (dir, older) = (test_folder("nuova"), test_folder("vecchia"));
        std::fs::create_dir_all(&older).unwrap();
        std::fs::create_dir_all(dir.join("web-ab12/x")).unwrap();
        std::fs::create_dir_all(dir.join("scorta")).unwrap();
        std::fs::write(older.join("impostazioni.json"), r#"{"indirizzo":"https://posta.example.com/","chiave":null,"avvisi":false,"ultimo":7,"blocco":true,"lingua":"de","cartella":null}"#).unwrap();
        let d = Store::open_from(dir.clone(), Some(&older));
        d.leave_older();
        let i = d.load();
        assert_eq!(
            (i.addr.as_str(), i.notices, i.latest, i.lock, i.language.as_deref(), i.zoom),
            ("https://posta.example.com/", false, 7, true, Some("de"), Settings::default().zoom)
        );
        assert!(
            !dir.join("web-ab12").exists() && dir.join("scorta").exists() && older.join("impostazioni.json").exists()
        );
        // From then on its own count.
        d.change(|i| i.latest = 9);
        assert_eq!(Store::open_from(dir.clone(), Some(&older)).load().latest, 9);
        // The room of the copy: the old usual one becomes the new, one chosen stays, and what is chosen now wins.
        for (written, room) in [
            (r#"{"copia":false,"copia_mb":500}"#, 1024),
            (r#"{"copia":true,"copia_mb":250}"#, 250),
            (r#"{"copia_mb":5000}"#, 5120),
        ] {
            std::fs::write(dir.join("impostazioni.json"), written).unwrap();
            assert_eq!(Store::open(dir.clone()).load().offline_room, room);
        }
        Store::open(dir.clone()).change(|i| i.offline_room = 500);
        assert_eq!(Store::open(dir.clone()).load().offline_room, 500);
        for d in [dir, older] {
            std::fs::remove_dir_all(d).unwrap()
        }
    }
    #[test]
    fn nothing_locked_before_the_sign_in() {
        let dir = test_folder("prima");
        let d = Store::open(dir.clone());
        let k = d.stash_key();
        d.expired("altro");
        d.set_sign_in(None);
        assert!(!dir.join("accesso").exists());
        d.set_sign_in(Some("a=b".into()));
        let d = Store::open(dir.clone());
        assert_eq!((d.sign_in().as_deref(), d.stash_key()), (Some("a=b"), k));
        // One that can't be opened now stays as it is.
        std::fs::write(dir.join("accesso"), b"posta1x").unwrap();
        Store::open(dir.clone()).stash_key();
        assert_eq!(std::fs::read(dir.join("accesso")).unwrap(), b"posta1x");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn unreadable_on_windows() {
        let c = close(b"segreto").unwrap();
        assert!(!c.windows(7).any(|w| w == b"segreto"));
        assert_eq!(reopen(&c).unwrap(), b"segreto");
        assert!(reopen(b"altro").is_none())
    }
    #[cfg(not(windows))]
    #[test]
    fn unreadable_on_linux() {
        let c = close(br#"{"accesso":"segreto"}"#).unwrap();
        assert!(!c.windows(7).any(|w| w == b"segreto") && c.starts_with(LOCKED));
        assert_eq!(reopen(&c).unwrap(), br#"{"accesso":"segreto"}"#);
        let mut other = c.clone();
        *other.last_mut().unwrap() ^= 1;
        assert!(reopen(&other).is_none() && reopen(b"posta1x").is_none());
        // Without a keyring, and in what is found there from before: never the key of the mail.
        assert_eq!(
            reopen(br#"{"accesso":"a","scorta":"b"}"#).unwrap(),
            br#"{"accesso":"a","scorta":null,"gettone":null}"#
        );
    }
}
