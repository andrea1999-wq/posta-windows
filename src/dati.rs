//! What stays on this computer: the settings, and apart, locked by Windows for this user only, the sign-in and the key of the
//! mail kept on disk (`scorta.rs`).
use crate::rete;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{path::{Path, PathBuf}, sync::Mutex};

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Impostazioni {
    pub indirizzo: String,
    /// Key of the certificate the user confirmed, only if it's self-made.
    pub chiave: Option<String>,
    pub avvisi: bool,
    /// Number of the latest notification received.
    pub ultimo: i64,
    /// Asks for Windows Hello to open the mail.
    pub blocco: bool,
    /// The one chosen in Posta; None: the computer's.
    pub lingua: Option<String>,
    pub tema: String,
    pub tinta: String,
    /// Size of the whole interface, in percent.
    pub scala: u32,
    pub menu_sotto: bool,
    pub menu_largo: f32,
    pub elenco_largo: f32,
    pub finestra: (u32, u32),
    /// "user/repo" the updates come from, if not the usual one.
    pub repo: Option<String>,
    /// 0 month, 1 week, 2 list.
    pub vista_calendario: usize,
    pub ultimo_calendario: String,
    /// The message left half written, kept on the server under this name.
    pub a_meta: Option<String>,
}
impl Default for Impostazioni {
    fn default() -> Self {
        Impostazioni { indirizzo: String::new(), chiave: None, avvisi: true, ultimo: 0, blocco: false, lingua: None, tema: "system".into(), tinta: "blue".into(), scala: 100, menu_sotto: false, menu_largo: 240.0, elenco_largo: 400.0, finestra: (1280, 820), repo: None, vista_calendario: 0, ultimo_calendario: String::new(), a_meta: None }
    }
}
impl Impostazioni { pub fn url(&self) -> Option<reqwest::Url> { rete::indirizzo(&self.indirizzo).ok() } }

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Segreti { /** "name=value" of the session cookie. */ accesso: Option<String>, scorta: Option<String>, /** For updates from a private repository. */ gettone: Option<String> }

pub struct Dati { pub dir: PathBuf, i: Mutex<Impostazioni>, s: Mutex<Segreti> }
impl Dati {
    pub fn apri(dir: PathBuf) -> Self {
        riservata(&dir);
        let mut i: Impostazioni = std::fs::read(dir.join("impostazioni.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        i.chiave = i.chiave.filter(|k| rete::chiave_valida(k));
        i.scala = i.scala.clamp(80, 130);
        let s = std::fs::read(dir.join("accesso")).ok().and_then(|b| riapri(&b)).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Dati { dir, i: Mutex::new(i), s: Mutex::new(s) }
    }
    pub fn leggi(&self) -> Impostazioni { self.i.lock().unwrap().clone() }
    pub fn cambia(&self, f: impl FnOnce(&mut Impostazioni)) {
        let mut i = self.i.lock().unwrap();
        f(&mut i);
        if let Ok(b) = serde_json::to_vec_pretty(&*i) { scrivi(&self.dir.join("impostazioni.json"), &b) }
    }
    pub fn accesso(&self) -> Option<String> { self.s.lock().unwrap().accesso.clone() }
    pub fn entra(&self, a: Option<String>) { let mut s = self.s.lock().unwrap(); if s.accesso != a { s.accesso = a; self.salva(&s) } }
    pub fn gettone(&self) -> Option<String> { self.s.lock().unwrap().gettone.clone() }
    pub fn metti_gettone(&self, g: Option<String>) { let mut s = self.s.lock().unwrap(); s.gettone = g; self.salva(&s) }
    /// Only if it's still the refused one: another request may have just signed in again.
    pub fn scaduto(&self, vecchio: &str) { let mut s = self.s.lock().unwrap(); if s.accesso.as_deref() == Some(vecchio) { s.accesso = None; self.salva(&s) } }
    /// The key of the mail kept on disk; made the first time.
    pub fn chiave_scorta(&self) -> [u8; 32] {
        let mut s = self.s.lock().unwrap();
        if let Some(k) = s.scorta.as_ref().and_then(|k| STANDARD.decode(k).ok()).and_then(|k| k.try_into().ok()) { return k }
        let mut k = [0u8; 32];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut k).expect("numeri a caso");
        s.scorta = Some(STANDARD.encode(k));
        self.salva(&s);
        k
    }
    fn salva(&self, s: &Segreti) { if let Some(b) = serde_json::to_vec(s).ok().and_then(|b| chiudi(&b)) { scrivi(&self.dir.join("accesso"), &b) } }
}

/// Another file first, then the swap: an interruption doesn't leave half a file.
pub fn scrivi(f: &Path, b: &[u8]) {
    let nuovo = f.with_extension("nuovo");
    let r = std::fs::write(&nuovo, b).and_then(|()| { solo_mio(&nuovo, 0o600); std::fs::rename(&nuovo, f) });
    if let Err(e) = r { eprintln!("{}: {e}", f.display()) }
}
pub fn riservata(d: &Path) { let _ = std::fs::create_dir_all(d); solo_mio(d, 0o700); }
#[cfg(unix)]
fn solo_mio(f: &Path, m: u32) { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(f, std::fs::Permissions::from_mode(m)); }
#[cfg(not(unix))]
fn solo_mio(_: &Path, _: u32) {}

/// Windows locks it for this user of this computer. On Linux the file is readable by the user alone.
#[cfg(windows)]
fn dpapi(b: &[u8], chiude: bool) -> Option<Vec<u8>> {
    use windows::Win32::{Foundation::{HLOCAL, LocalFree}, Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData}};
    let dentro = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut fuori = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if chiude { CryptProtectData(&dentro, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut fuori) } else { CryptUnprotectData(&dentro, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut fuori) }.ok()?;
        let o = std::slice::from_raw_parts(fuori.pbData, fuori.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(fuori.pbData as _)));
        Some(o)
    }
}
#[cfg(windows)]
fn chiudi(b: &[u8]) -> Option<Vec<u8>> { dpapi(b, true) }
#[cfg(windows)]
fn riapri(b: &[u8]) -> Option<Vec<u8>> { dpapi(b, false) }
#[cfg(not(windows))]
fn chiudi(b: &[u8]) -> Option<Vec<u8>> { Some(b.to_vec()) }
#[cfg(not(windows))]
fn riapri(b: &[u8]) -> Option<Vec<u8>> { Some(b.to_vec()) }

#[cfg(test)]
pub fn cartella_prova(nome: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("posta-pc-{nome}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}
#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn restano_e_l_accesso_e_a_parte() {
        let dir = cartella_prova("dati");
        let d = Dati::apri(dir.clone());
        d.cambia(|i| { i.indirizzo = "https://posta.example.com/".into(); i.scala = 500 });
        d.entra(Some("__Host-posta=segreto".into()));
        let k = d.chiave_scorta();
        let d = Dati::apri(dir.clone());
        assert_eq!((d.leggi().scala, d.leggi().url().unwrap().as_str().to_string()), (130, "https://posta.example.com/".into()));
        assert_eq!((d.accesso().as_deref(), d.chiave_scorta()), (Some("__Host-posta=segreto"), k));
        assert!(!std::fs::read_to_string(dir.join("impostazioni.json")).unwrap().contains("segreto"));
        d.scaduto("altro"); assert!(d.accesso().is_some());
        d.scaduto("__Host-posta=segreto"); assert!(d.accesso().is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn su_windows_e_illeggibile() { let c = chiudi(b"segreto").unwrap(); assert!(!c.windows(7).any(|w| w == b"segreto")); assert_eq!(riapri(&c).unwrap(), b"segreto"); assert!(riapri(b"altro").is_none()) }
}
