//! Updates from the GitHub releases: if they can't be reached, nothing happens.
//! Only what is signed with our key and is newer gets installed, and never while the window is being used. The repository is public;
//! another one can be chosen, and a token given if that one is private.
use crate::{app::then, net, popups, store::Store};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::StreamExt;
use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::Notify;

/// "user/repo" and the public key: whoever builds puts them (`strumenti/canale.mjs`). Without a key the program looks for nothing.
const REPO: Option<&str> = option_env!("POSTA_UPDATE_REPO");
const SIGNATURE: Option<&str> = option_env!("POSTA_UPDATE_SIGNATURE");
static SEARCH: LazyLock<Notify> = LazyLock::new(Notify::new);
/// The window is on the screen, or a message is being written: not now.
pub static BUSY: AtomicBool = AtomicBool::new(true);
pub fn search_now() {
    SEARCH.notify_one()
}
pub fn repo(s: &str) -> Option<String> {
    let s = s.trim().trim_start_matches("https://github.com/").trim_end_matches('/');
    let (a, b) = s.split_once('/')?;
    let good = |x: &str| {
        !x.is_empty()
            && !x.starts_with('.')
            && x.len() < 101
            && x.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    (good(a) && good(b)).then(|| format!("{a}/{b}"))
}
pub fn place(d: &Store) -> String {
    d.load().repo.as_deref().and_then(repo).or_else(|| REPO.and_then(repo)).unwrap_or_default()
}

#[derive(serde::Deserialize)]
struct Package {
    file: String,
    sha256: String,
    #[serde(rename = "misura")]
    measure: u64,
}
#[derive(serde::Deserialize)]
struct Notice {
    #[serde(rename = "versione")]
    version: String,
    /** By kind: see `kind`. */
    #[serde(flatten)]
    packages: HashMap<String, serde_json::Value>,
}
fn number(v: &str) -> Option<[u32; 3]> {
    let mut i = v.split('.').map(|x| if x.bytes().all(|b| b.is_ascii_digit()) { x.parse().ok() } else { None });
    let n = [i.next()??, i.next()??, i.next()??];
    i.next().is_none().then_some(n)
}
/// First line: the signature. The rest is the notice, read only if the signature is right.
fn verified<'a>(b: &'a [u8], key: &str) -> Option<&'a [u8]> {
    let n = b.iter().position(|c| *c == b'\n')?;
    let (sign_off, key) = (STANDARD.decode(&b[..n]).ok()?, STANDARD.decode(key).ok()?);
    let caption = &b[n + 1..];
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, key).verify(caption, &sign_off).ok().map(|_| caption)
}
fn newer(caption: &[u8], current: &str, kind: &str) -> Option<(String, Package)> {
    let mut a: Notice = serde_json::from_slice(caption).ok()?;
    let p: Package = serde_json::from_value(a.packages.remove(kind)?).ok()?;
    let good = p.file.len() < 100
        && p.file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && p.measure < 200 << 20;
    (good && number(&a.version)? > number(current)?).then_some((a.version, p))
}

enum Failure {
    Missing,
    More(String),
}
impl<E: std::fmt::Display> From<E> for Failure {
    fn from(e: E) -> Self {
        Failure::More(e.to_string())
    }
}
impl Failure {
    fn explain(&self) -> String {
        match self {
            Failure::Missing => tr!("Qui non trovo aggiornamenti: controlla il nome della repo."),
            Failure::More(_) => tr!("Non riesco a cercare aggiornamenti: controlla il collegamento a Internet"),
        }
    }
}
struct Source {
    http: reqwest::Client,
    repo: String,
    token: Option<String>,
    /** Name and address of the files of the latest release, if there is a token. */
    file: Vec<(String, String)>,
}
impl Source {
    async fn open(d: &Store) -> Result<Self, Failure> {
        let mut f = Source { http: net::download()?, repo: place(d), token: d.token(), file: vec![] };
        // A private repository answers only through the API.
        // A token that has expired must not get in the way of a public one.
        if f.token.is_some() {
            match f.listed().await {
                Ok(l) => f.file = l,
                Err(Failure::Missing) => f.token = None,
                Err(e) => return Err(e),
            }
        }
        Ok(f)
    }
    async fn listed(&self) -> Result<Vec<(String, String)>, Failure> {
        let b = self
            .download(
                &format!("https://api.github.com/repos/{}/releases/latest", self.repo),
                "application/vnd.github+json",
                2 << 20,
                25,
            )
            .await?;
        let v: serde_json::Value = serde_json::from_slice(&b)?;
        Ok(v["assets"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| {
                Some((
                    a["name"].as_str()?.into(),
                    a["url"].as_str().filter(|u| u.starts_with("https://api.github.com/"))?.into(),
                ))
            })
            .collect())
    }
    async fn download(&self, u: &str, variant: &str, maximum: u64, time_of: u64) -> Result<Vec<u8>, Failure> {
        let mut r = self
            .http
            .get(u)
            .timeout(Duration::from_secs(time_of))
            .header("accept", variant)
            .header("user-agent", "Posta");
        if let Some(g) = &self.token {
            r = r.header("authorization", format!("Bearer {g}"))
        }
        let r = r.send().await?;
        match r.status().as_u16() {
            200 => {}
            401 | 403 | 404 => return Err(Failure::Missing),
            s => return Err(Failure::More(format!("HTTP {s}"))),
        }
        let (mut s, mut b) = (r.bytes_stream(), vec![]);
        while let Some(p) = s.next().await {
            b.extend_from_slice(&p?);
            if b.len() as u64 > maximum {
                return Err(Failure::More("più grande del previsto".into()));
            }
        }
        Ok(b)
    }
    async fn file(&self, label: &str, version: Option<&str>, maximum: u64, time_of: u64) -> Result<Vec<u8>, Failure> {
        let u = if self.token.is_some() {
            self.file.iter().find(|f| f.0 == label).map(|f| f.1.clone()).ok_or(Failure::Missing)?
        } else {
            format!(
                "https://github.com/{}/releases/{}{label}",
                self.repo,
                version.map_or("latest/download/".into(), |v| format!("download/v{v}/"))
            )
        };
        self.download(&u, "application/octet-stream", maximum, time_of).await
    }
}
enum Found {
    Nothing,
    Ready(String, PathBuf, String),
}
async fn search(d: &Store, dir: &Path, kind: &str) -> Result<Found, Failure> {
    let f = Source::open(d).await?;
    let b = f.file("ultima.txt", None, 65536, 25).await?;
    let caption = verified(&b, SIGNATURE.unwrap_or("")).ok_or("la firma dell'aggiornamento non è valida")?;
    let Some((v, p)) = newer(caption, env!("CARGO_PKG_VERSION"), kind) else {
        let _ = std::fs::remove_dir_all(dir);
        return Ok(Found::Nothing);
    };
    let here = dir.join(format!("Posta-{v}{}", ending(kind)));
    if !intact(&here, &p.sha256) {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir)?;
        let b = f.file(&p.file, Some(&v), p.measure, 900).await?;
        if hex(&b) != p.sha256 {
            return Err("il pacchetto non corrisponde a quello firmato".into());
        }
        std::fs::write(&here, b)?;
        if !intact(&here, &p.sha256) {
            return Err("il pacchetto scritto su disco non è integro".into());
        }
    }
    Ok(Found::Ready(v, here, p.sha256))
}
fn hex(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}
fn attempts(dir: &Path) -> u32 {
    std::fs::read_to_string(dir.join("tentativi")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0)
}
fn intact(f: &Path, sha: &str) -> bool {
    std::fs::read(f).is_ok_and(|b| hex(&b) == sha)
}

/// Where the packages of Linux put the program, and what goes with it.
pub const PROGRAM: &str = "/usr/bin/Posta";
#[cfg(unix)]
const HELPER: &str = "/usr/lib/posta-app/install";
/// "deb", "rpm" or "arch", if this copy comes from a package. Asked once, at the start: after an update the running file has no name any more.
pub fn packaged() -> Option<&'static str> {
    static KIND: LazyLock<Option<&'static str>> = LazyLock::new(|| {
        if cfg!(windows) || std::env::current_exe().ok()? != Path::new(PROGRAM) {
            return None;
        }
        let k = std::fs::read_to_string("/usr/lib/posta-app/kind").ok()?;
        ["deb", "rpm", "arch"].into_iter().find(|x| *x == k.trim())
    });
    *KIND
}
/// Under which name the notice has what this copy updates with; None: built by hand, there is nothing to replace.
fn kind() -> Option<&'static str> {
    if cfg!(windows) { Some("windows") } else { packaged().or_else(|| appimage().map(|_| "linux")) }
}
fn ending(kind: &str) -> &'static str {
    match kind {
        "windows" => "-installa.exe",
        "deb" => ".deb",
        "rpm" => ".rpm",
        "arch" => ".pkg.tar.zst",
        _ => ".AppImage",
    }
}

/// The AppImage this copy runs from. Without one (built by hand) there is nothing to replace.
fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file())
}
/// The new one takes the place of the old one in one go: an interruption doesn't leave half a file.
#[cfg(unix)]
fn replace(new: &Path, old_one: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut n = old_one.as_os_str().to_owned();
    n.push(".nuovo");
    let n = PathBuf::from(n);
    let r = std::fs::copy(new, &n)
        .and_then(|_| std::fs::set_permissions(&n, std::fs::Permissions::from_mode(0o755)))
        .and_then(|()| std::fs::File::open(&n)?.sync_all())
        .and_then(|()| std::fs::rename(&n, old_one));
    if r.is_err() {
        let _ = std::fs::remove_file(&n);
    }
    r
}
#[cfg(unix)]
fn install(f: &Path, show: bool) -> std::io::Result<()> {
    let here = appimage().ok_or(std::io::ErrorKind::NotFound)?;
    replace(f, &here)?;
    reopen(&here, show)
}
#[cfg(unix)]
fn reopen(here: &Path, show: bool) -> std::io::Result<()> {
    // It opens again only after this copy has closed, otherwise the new one would find Posta already running.
    std::process::Command::new("/bin/sh")
        .args(["-c", "n=0; while kill -0 \"$1\" 2>/dev/null && [ $n -lt 150 ]; do sleep 0.1; n=$((n+1)); done; if [ -n \"$2\" ]; then exec \"$0\"; else exec \"$0\" --hidden; fi"])
        .arg(here)
        .arg(std::process::id().to_string())
        .arg(if show { "si" } else { "" })
        .spawn()?;
    let _ = slint::quit_event_loop();
    Ok(())
}
/// A package belongs to the system: the system asks for the password, then the helper checks the file again and installs it.
#[cfg(unix)]
fn with_password(kind: &'static str, f: PathBuf, sha: String, page: String) {
    std::thread::spawn(move || {
        let r = std::process::Command::new("pkexec").arg(HELPER).arg(kind).arg(&f).arg(&sha).status();
        match r.as_ref().ok().and_then(|s| s.code()) {
            Some(0) => then(|a| {
                if a.writes() {
                    a.say(&tr!("Aggiornamento installato: vale dalla prossima apertura."))
                } else if let Err(e) = reopen(Path::new(PROGRAM), true) {
                    eprintln!("Posta non si riapre: {e}")
                }
            }),
            // The password was not given.
            Some(126) => say(&tr!("Aggiornamento non installato.")),
            _ => {
                eprintln!("aggiornamento non installato: {r:?}");
                say(&tr!("Non riesco a installare l’aggiornamento: apro la pagina da cui scaricarlo."));
                crate::file::outside(&page)
            }
        }
    });
}
#[cfg(windows)]
fn with_password(_: &'static str, _: PathBuf, _: String, _: String) {}
/// The setup closes Posta, replaces it and opens it again.
#[cfg(windows)]
fn install(f: &Path, show: bool) -> std::io::Result<()> {
    let mut c = std::process::Command::new(f);
    c.arg("/S");
    if show {
        c.arg("/SHOW");
    }
    c.spawn()?;
    let _ = slint::quit_event_loop();
    Ok(())
}

/// Asks, once per version found; installs by itself only with the window closed.
pub async fn run(d: Arc<Store>) {
    let Some(kind) = kind().filter(|_| SIGNATURE.is_some()) else {
        loop {
            SEARCH.notified().await;
            say(&tr!("Questa versione non si aggiorna da sola"))
        }
    };
    let dir = d.dir.join("aggiornamento");
    let (mut waiting, mut told) = (Duration::from_secs(20), String::new());
    loop {
        let asked_for = tokio::select! { _ = tokio::time::sleep(waiting) => false, _ = SEARCH.notified() => true };
        // Without a connection it tries again soon, otherwise every three hours.
        waiting = Duration::from_secs(20 * 60);
        match search(&d, &dir, kind).await {
            Err(e) => {
                if let Failure::More(x) = &e {
                    eprintln!("aggiornamenti: {x}")
                }
                if asked_for {
                    say(&e.explain())
                }
            }
            Ok(Found::Nothing) => {
                waiting = Duration::from_secs(3 * 3600);
                if asked_for {
                    say(&tr!("Hai già la versione più recente"))
                }
            }
            // Never the password out of nowhere: the question waits for the window to be open, and comes once per version.
            Ok(Found::Ready(v, f, sha)) if packaged().is_some() => {
                waiting = Duration::from_secs(if told == v { 3 * 3600 } else { 60 });
                if asked_for || told != v && BUSY.load(Ordering::Relaxed) {
                    told = v.clone();
                    waiting = Duration::from_secs(3 * 3600);
                    let page = format!("https://github.com/{}/releases/latest", place(&d));
                    then(move |a| {
                        a.front();
                        a.ask(
                            &tr!("Aggiornamento di Posta"),
                            &tr!("La versione {0} è pronta. Per installarla il sistema chiede la password, poi Posta si chiude e si riapre.", v),
                            &tr!("Installa ora"),
                            false,
                            move |a| {
                                if a.writes() {
                                    a.say(&tr!("Prima finisci il messaggio che stai scrivendo."))
                                } else {
                                    with_password(kind, f, sha, page)
                                }
                            },
                        )
                    });
                }
            }
            Ok(Found::Ready(v, f, _)) => {
                // After three failures it doesn't insist: the command stays.
                let n = attempts(&dir);
                if n < 3 && !BUSY.load(Ordering::Relaxed) {
                    let _ = std::fs::write(dir.join("tentativi"), (n + 1).to_string());
                    if let Err(e) = install(&f, false) { eprintln!("aggiornamento non avviato: {e}") } else { return }
                } else if asked_for || told != v {
                    told = v.clone();
                    let f = f.clone();
                    then(move |a| {
                        a.front();
                        a.ask(
                            &tr!("Aggiornamento di Posta"),
                            &tr!("La versione {0} è pronta. Installandola ora Posta si chiude e si riapre; altrimenti si installa da sola quando chiudi la finestra.", v),
                            &tr!("Installa ora"),
                            false,
                            move |a| {
                                if a.writes() {
                                    a.say(&tr!("Prima finisci il messaggio che stai scrivendo."))
                                } else if let Err(e) = install(&f, true) {
                                    eprintln!("aggiornamento non avviato: {e}");
                                    a.say(&tr!("Non riesco ad avviare l'aggiornamento"))
                                }
                            },
                        )
                    });
                }
                waiting = Duration::from_secs(if n < 3 { 60 } else { 3 * 3600 });
            }
        }
    }
}
/// Tries what was written in the settings before keeping it: reads and checks the notice, installs nothing.
pub async fn sample(d: Arc<Store>) -> Result<String, String> {
    let Some(k) = SIGNATURE else { return Err(tr!("Questa versione non si aggiorna da sola")) };
    let f = Source::open(&d).await.map_err(|e| e.explain())?;
    let b = f.file("ultima.txt", None, 65536, 25).await.map_err(|e| e.explain())?;
    let a: Notice = verified(&b, k)
        .and_then(|t| serde_json::from_slice(t).ok())
        .ok_or_else(|| tr!("Gli aggiornamenti di questa repo non sono firmati con la chiave di questa app."))?;
    Ok(tr!("Funziona: l'ultima versione è la {0}.", a.version))
}
fn say(t: &str) {
    popups::say(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::{
        rand::SystemRandom,
        signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair},
    };
    #[cfg(unix)]
    #[test]
    fn appimage_replaced_whole() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("posta-appimage-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("Posta.AppImage"), d.join("nuova"));
        std::fs::write(&a, "vecchia").unwrap();
        std::fs::write(&b, "nuova").unwrap();
        replace(&b, &a).unwrap();
        assert_eq!(std::fs::read(&a).unwrap(), b"nuova");
        assert_eq!(std::fs::metadata(&a).unwrap().permissions().mode() & 0o777, 0o755);
        assert!(replace(&d.join("manca"), &a).is_err());
        assert_eq!(std::fs::read(&a).unwrap(), b"nuova");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn only_signed_and_newer() {
        let r = SystemRandom::new();
        let new = || {
            EcdsaKeyPair::from_pkcs8(
                &ECDSA_P256_SHA256_ASN1_SIGNING,
                EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &r).unwrap().as_ref(),
                &r,
            )
            .unwrap()
        };
        let (k, other) = (new(), new());
        let t = br#"{"versione":"0.10.0","windows":{"file":"Posta-0.10.0-installa.exe","sha256":"ab","misura":5},"linux":{"file":"Posta-0.10.0-x86_64.AppImage","sha256":"ab","misura":5}}"#;
        let mut b = STANDARD.encode(k.sign(&r, t).unwrap()).into_bytes();
        b.push(b'\n');
        b.extend_from_slice(t);
        let p = STANDARD.encode(k.public_key());
        assert_eq!(verified(&b, &p), Some(&t[..]));
        assert!(verified(&b, &STANDARD.encode(other.public_key())).is_none());
        let n = b.len();
        b[n - 3] ^= 1;
        assert!(verified(&b, &p).is_none() && verified(b"x", &p).is_none());
        for k in ["windows", "linux"] {
            assert_eq!(newer(t, "0.9.9", k).unwrap().0, "0.10.0")
        }
        for v in ["0.10.0", "1.0.0"] {
            assert!(newer(t, v, "linux").is_none())
        }
        // A release without that package: nothing to install, and never another one's.
        assert!(newer(t, "0.9.9", "deb").is_none());
        let all = br#"{"versione":"0.10.0","deb":{"file":"Posta-0.10.0-amd64.deb","sha256":"cd","misura":5}}"#;
        assert_eq!(newer(all, "0.9.9", "deb").unwrap().1.sha256, "cd");
        assert!(newer(all, "0.9.9", "rpm").is_none());
        assert!(newer(br#"{"versione":"9.0.0","windows":{"file":"../x.exe","sha256":"ab","misura":5},"linux":{"file":"../x","sha256":"ab","misura":5}}"#, "0.1.0", "linux").is_none());
        for v in ["1.2", "1.2.3.4", "1.-2.3", "1.+2.3", "a.b.c", ""] {
            assert!(number(v).is_none(), "{v}")
        }
    }
    #[test]
    fn from_where() {
        for (s, r) in [
            ("nome/repo", Some("nome/repo")),
            (" https://github.com/nome/repo.x/ ", Some("nome/repo.x")),
            ("nome", None),
            ("a/b/c", None),
            ("nome/../x", None),
            ("https://altro.example/nome/repo", None),
        ] {
            assert_eq!(repo(s).as_deref(), r, "{s}")
        }
    }
}
