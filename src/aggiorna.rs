//! Updates from the GitHub releases: if they can't be reached, nothing happens.
//! Only what is signed with our key and is newer gets installed, and never while the window is being used. The repository can be
//! private: then a token is needed, kept with the sign-in.
use crate::{app::poi, dati::Dati, notifiche, rete};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::StreamExt;
use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
use sha2::{Digest, Sha256};
use std::{path::{Path, PathBuf}, sync::{Arc, LazyLock, atomic::{AtomicBool, Ordering}}, time::Duration};
use tokio::sync::Notify;

/// "user/repo" and the public key: whoever builds puts them (`strumenti/canale.mjs`). Without a key the program looks for nothing.
const REPO: Option<&str> = option_env!("POSTA_AGG_REPO");
const FIRMA: Option<&str> = option_env!("POSTA_AGG_FIRMA");
static CERCA: LazyLock<Notify> = LazyLock::new(Notify::new);
/// The window is on the screen, or a message is being written: not now.
pub static OCCUPATA: AtomicBool = AtomicBool::new(true);
pub fn cerca_ora() { CERCA.notify_one() }
pub fn repo(s: &str) -> Option<String> {
    let s = s.trim().trim_start_matches("https://github.com/").trim_end_matches('/');
    let (a, b) = s.split_once('/')?;
    let buono = |x: &str| !x.is_empty() && !x.starts_with('.') && x.len() < 101 && x.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    (buono(a) && buono(b)).then(|| format!("{a}/{b}"))
}
pub fn dove(d: &Dati) -> String { d.leggi().repo.as_deref().and_then(repo).or_else(|| REPO.and_then(repo)).unwrap_or_default() }

#[derive(serde::Deserialize)]
struct Pacchetto { file: String, sha256: String, misura: u64 }
#[derive(serde::Deserialize)]
struct Avviso { versione: String, windows: Option<Pacchetto>, linux: Option<Pacchetto> }
fn numero(v: &str) -> Option<[u32; 3]> {
    let mut i = v.split('.').map(|x| if x.bytes().all(|b| b.is_ascii_digit()) { x.parse().ok() } else { None });
    let n = [i.next()??, i.next()??, i.next()??];
    i.next().is_none().then_some(n)
}
/// First line: the signature. The rest is the notice, read only if the signature is right.
fn verificato<'a>(b: &'a [u8], chiave: &str) -> Option<&'a [u8]> {
    let n = b.iter().position(|c| *c == b'\n')?;
    let (firma, chiave) = (STANDARD.decode(&b[..n]).ok()?, STANDARD.decode(chiave).ok()?);
    let testo = &b[n + 1..];
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, chiave).verify(testo, &firma).ok().map(|_| testo)
}
fn nuovo(testo: &[u8], attuale: &str) -> Option<(String, Pacchetto)> {
    let a: Avviso = serde_json::from_slice(testo).ok()?;
    let p = if cfg!(windows) { a.windows } else { a.linux }?;
    let buono = p.file.len() < 100 && p.file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) && p.misura < 200 << 20;
    (buono && numero(&a.versione)? > numero(attuale)?).then_some((a.versione, p))
}

enum Guasto { Assente(u16), Altro(String) }
impl<E: std::fmt::Display> From<E> for Guasto { fn from(e: E) -> Self { Guasto::Altro(e.to_string()) } }
impl Guasto {
    fn spiega(&self) -> String { match self {
        Guasto::Assente(401) => tr!("GitHub non accetta il token: è scaduto o sbagliato."),
        Guasto::Assente(_) => tr!("Non trovo aggiornamenti. Se la repo è privata serve il token: Impostazioni, Questo computer."),
        Guasto::Altro(_) => tr!("Non riesco a cercare aggiornamenti: controlla il collegamento a Internet"),
    } }
}
struct Fonte { http: reqwest::Client, repo: String, gettone: Option<String>, /** Name and address of the files of the latest release, if there is a token. */ file: Vec<(String, String)> }
impl Fonte {
    async fn apri(d: &Dati) -> Result<Self, Guasto> {
        let mut f = Fonte { http: rete::scarica()?, repo: dove(d), gettone: d.gettone(), file: vec![] };
        // A private repository answers only through the API.
        if f.gettone.is_some() {
            let b = f.prendi(&format!("https://api.github.com/repos/{}/releases/latest", f.repo), "application/vnd.github+json", 2 << 20, 25).await?;
            let v: serde_json::Value = serde_json::from_slice(&b)?;
            f.file = v["assets"].as_array().into_iter().flatten().filter_map(|a| Some((a["name"].as_str()?.into(), a["url"].as_str().filter(|u| u.starts_with("https://api.github.com/"))?.into()))).collect();
        }
        Ok(f)
    }
    async fn prendi(&self, u: &str, tipo: &str, massimo: u64, tempo: u64) -> Result<Vec<u8>, Guasto> {
        let mut r = self.http.get(u).timeout(Duration::from_secs(tempo)).header("accept", tipo).header("user-agent", "PostaPC");
        if let Some(g) = &self.gettone { r = r.header("authorization", format!("Bearer {g}")) }
        let r = r.send().await?;
        match r.status().as_u16() { 200 => {}, s @ (401 | 403 | 404) => return Err(Guasto::Assente(s)), s => return Err(Guasto::Altro(format!("HTTP {s}"))) }
        let (mut s, mut b) = (r.bytes_stream(), vec![]);
        while let Some(p) = s.next().await { b.extend_from_slice(&p?); if b.len() as u64 > massimo { return Err(Guasto::Altro("più grande del previsto".into())) } }
        Ok(b)
    }
    async fn file(&self, nome: &str, versione: Option<&str>, massimo: u64, tempo: u64) -> Result<Vec<u8>, Guasto> {
        let u = if self.gettone.is_some() { self.file.iter().find(|f| f.0 == nome).map(|f| f.1.clone()).ok_or(Guasto::Assente(404))? }
            else { format!("https://github.com/{}/releases/{}{nome}", self.repo, versione.map_or("latest/download/".into(), |v| format!("download/v{v}/"))) };
        self.prendi(&u, "application/octet-stream", massimo, tempo).await
    }
}
enum Trovato { Niente, Pronto(String, PathBuf) }
async fn cerca(d: &Dati, dir: &Path) -> Result<Trovato, Guasto> {
    let f = Fonte::apri(d).await?;
    let b = f.file("ultima.txt", None, 65536, 25).await?;
    let testo = verificato(&b, FIRMA.unwrap_or("")).ok_or("la firma dell'aggiornamento non è valida")?;
    let Some((v, p)) = nuovo(testo, env!("CARGO_PKG_VERSION")) else { let _ = std::fs::remove_dir_all(dir); return Ok(Trovato::Niente) };
    let qui = dir.join(format!("PostaPC-{v}{}", if cfg!(windows) { "-installa.exe" } else { ".AppImage" }));
    if !intatto(&qui, &p.sha256) {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir)?;
        let b = f.file(&p.file, Some(&v), p.misura, 900).await?;
        if esa(&b) != p.sha256 { return Err("il pacchetto non corrisponde a quello firmato".into()) }
        std::fs::write(&qui, b)?;
        if !intatto(&qui, &p.sha256) { return Err("il pacchetto scritto su disco non è integro".into()) }
    }
    Ok(Trovato::Pronto(v, qui))
}
fn esa(b: &[u8]) -> String { Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect() }
fn tentativi(dir: &Path) -> u32 { std::fs::read_to_string(dir.join("tentativi")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0) }
fn intatto(f: &Path, sha: &str) -> bool { std::fs::read(f).is_ok_and(|b| esa(&b) == sha) }

/// The AppImage this copy runs from. Without one (built by hand) there is nothing to replace.
fn appimage() -> Option<PathBuf> { std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file()) }
/// The new one takes the place of the old one in one go: an interruption doesn't leave half a file.
#[cfg(unix)]
fn sostituisci(nuova: &Path, vecchia: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut n = vecchia.as_os_str().to_owned(); n.push(".nuovo"); let n = PathBuf::from(n);
    let r = std::fs::copy(nuova, &n).and_then(|_| std::fs::set_permissions(&n, std::fs::Permissions::from_mode(0o755))).and_then(|()| std::fs::File::open(&n)?.sync_all()).and_then(|()| std::fs::rename(&n, vecchia));
    if r.is_err() { let _ = std::fs::remove_file(&n); }
    r
}
#[cfg(unix)]
fn installa(f: &Path, mostra: bool) -> std::io::Result<()> {
    let qui = appimage().ok_or(std::io::ErrorKind::NotFound)?;
    sostituisci(f, &qui)?;
    // It opens again only after this copy has closed, otherwise the new one would find Posta already running.
    std::process::Command::new("/bin/sh").args(["-c", "n=0; while kill -0 \"$1\" 2>/dev/null && [ $n -lt 150 ]; do sleep 0.1; n=$((n+1)); done; if [ -n \"$2\" ]; then exec \"$0\"; else exec \"$0\" --nascosta; fi"]).arg(&qui).arg(std::process::id().to_string()).arg(if mostra { "si" } else { "" }).spawn()?;
    let _ = slint::quit_event_loop();
    Ok(())
}
/// The setup closes Posta, replaces it and opens it again.
#[cfg(windows)]
fn installa(f: &Path, mostra: bool) -> std::io::Result<()> {
    let mut c = std::process::Command::new(f);
    c.arg("/S");
    if mostra { c.arg("/MOSTRA"); }
    c.spawn()?;
    let _ = slint::quit_event_loop();
    Ok(())
}


/// Asks, once per version found; installs by itself only with the window closed.
pub async fn gira(d: Arc<Dati>) {
    if FIRMA.is_none() || !cfg!(windows) && appimage().is_none() { loop { CERCA.notified().await; dillo(&tr!("Questa versione non si aggiorna da sola")) } }
    let dir = d.dir.join("aggiornamento");
    let (mut attesa, mut detta) = (Duration::from_secs(20), String::new());
    loop {
        let chiesto = tokio::select! { _ = tokio::time::sleep(attesa) => false, _ = CERCA.notified() => true };
        // Without a connection it tries again soon, otherwise every three hours.
        attesa = Duration::from_secs(20 * 60);
        match cerca(&d, &dir).await {
            Err(e) => { if let Guasto::Altro(x) = &e { eprintln!("aggiornamenti: {x}") } if chiesto { dillo(&e.spiega()) } }
            Ok(Trovato::Niente) => { attesa = Duration::from_secs(3 * 3600); if chiesto { dillo(&tr!("Hai già la versione più recente")) } }
            Ok(Trovato::Pronto(v, f)) => {
                // After three failures it doesn't insist: the command stays.
                let n = tentativi(&dir);
                if n < 3 && !OCCUPATA.load(Ordering::Relaxed) {
                    let _ = std::fs::write(dir.join("tentativi"), (n + 1).to_string());
                    if let Err(e) = installa(&f, false) { eprintln!("aggiornamento non avviato: {e}") } else { return }
                } else if chiesto || detta != v {
                    detta = v.clone();
                    let f = f.clone();
                    poi(move |a| { a.davanti(); a.chiedi(&tr!("Aggiornamento di Posta"), &tr!("La versione {0} è pronta. Installandola ora Posta si chiude e si riapre; altrimenti si installa da sola quando chiudi la finestra.", v), &tr!("Installa ora"), false, move |a| if a.scrive() { a.di(&tr!("Prima finisci il messaggio che stai scrivendo.")) } else if let Err(e) = installa(&f, true) { eprintln!("aggiornamento non avviato: {e}"); a.di(&tr!("Non riesco ad avviare l'aggiornamento")) }) });
                }
                attesa = Duration::from_secs(if n < 3 { 60 } else { 3 * 3600 });
            }
        }
    }
}
/// Tries what was written in the settings before keeping it: reads and checks the notice, installs nothing.
pub async fn assaggia(d: Arc<Dati>) -> Result<String, String> {
    let Some(k) = FIRMA else { return Err(tr!("Questa versione non si aggiorna da sola")) };
    let f = Fonte::apri(&d).await.map_err(|e| e.spiega())?;
    let b = f.file("ultima.txt", None, 65536, 25).await.map_err(|e| e.spiega())?;
    let a: Avviso = verificato(&b, k).and_then(|t| serde_json::from_slice(t).ok()).ok_or_else(|| tr!("Gli aggiornamenti di questa repo non sono firmati con la chiave di questa app."))?;
    Ok(tr!("Funziona: l'ultima versione è la {0}.", a.versione))
}
fn dillo(t: &str) { notifiche::mostra("Posta", t, "aggiornamento", "/") }

#[cfg(test)]
mod prove {
    use super::*;
    use ring::{rand::SystemRandom, signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair}};
    #[cfg(unix)]
    #[test]
    fn appimage_sostituita_intera() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("posta-appimage-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("Posta.AppImage"), d.join("nuova")); std::fs::write(&a, "vecchia").unwrap(); std::fs::write(&b, "nuova").unwrap();
        sostituisci(&b, &a).unwrap();
        assert_eq!(std::fs::read(&a).unwrap(), b"nuova"); assert_eq!(std::fs::metadata(&a).unwrap().permissions().mode() & 0o777, 0o755);
        assert!(sostituisci(&d.join("manca"), &a).is_err()); assert_eq!(std::fs::read(&a).unwrap(), b"nuova"); assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn solo_firmati_e_piu_nuovi() {
        let r = SystemRandom::new();
        let nuova = || EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &r).unwrap().as_ref(), &r).unwrap();
        let (k, altra) = (nuova(), nuova());
        let t = br#"{"versione":"0.10.0","windows":{"file":"PostaPC-0.10.0-installa.exe","sha256":"ab","misura":5},"linux":{"file":"PostaPC-0.10.0-x86_64.AppImage","sha256":"ab","misura":5}}"#;
        let mut b = STANDARD.encode(k.sign(&r, t).unwrap()).into_bytes();
        b.push(b'\n'); b.extend_from_slice(t);
        let p = STANDARD.encode(k.public_key());
        assert_eq!(verificato(&b, &p), Some(&t[..]));
        assert!(verificato(&b, &STANDARD.encode(altra.public_key())).is_none());
        let n = b.len(); b[n - 3] ^= 1;
        assert!(verificato(&b, &p).is_none() && verificato(b"x", &p).is_none());
        assert_eq!(nuovo(t, "0.9.9").unwrap().0, "0.10.0");
        for v in ["0.10.0", "1.0.0"] { assert!(nuovo(t, v).is_none()) }
        assert!(nuovo(br#"{"versione":"9.0.0","windows":{"file":"../x.exe","sha256":"ab","misura":5},"linux":{"file":"../x","sha256":"ab","misura":5}}"#, "0.1.0").is_none());
        for v in ["1.2", "1.2.3.4", "1.-2.3", "1.+2.3", "a.b.c", ""] { assert!(numero(v).is_none(), "{v}") }
    }
    #[test]
    fn da_dove() {
        for (s, r) in [("nome/repo", Some("nome/repo")), (" https://github.com/nome/repo.x/ ", Some("nome/repo.x")), ("nome", None), ("a/b/c", None), ("nome/../x", None), ("https://altro.example/nome/repo", None)] { assert_eq!(repo(s).as_deref(), r, "{s}") }
    }
}
