//! The private networks inside Posta: WireGuard, OpenVPN and ZeroTier. The work is done by `posta-tunnel` (`tunnel/` in this
//! repo), which Posta starts next to itself and which ends with it. It opens a SOCKS5 door on this computer, with a password made
//! up each time: from there on it's a proxy like the others of `way.rs`. Nothing else on the computer goes through it.
use crate::{
    store::Store,
    way::{NAMES, Way},
};
use serde::Deserialize;
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{ChildStdin, Command, Stdio},
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use tokio::{sync::watch, time::timeout};

pub const WIREGUARD: usize = 3;
pub const OPENVPN: usize = 4;
pub const ZEROTIER: usize = 5;

/// What the engine says, one line of JSON at a time: `Said` in `tunnel/main.go`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Said {
    port: u16,
    user: String,
    word: String,
    state: String,
    why: String,
    detail: String,
    node: String,
    keep: String,
}
/// How it stands now.
#[derive(Clone, Default)]
struct News {
    door: Option<Way>,
    /// "", "wait", "up" or "off".
    state: String,
    why: String,
    node: String,
}
impl News {
    /// Nothing better is coming without the user: it's there, it's over, or the network doesn't let this device in.
    fn settled(&self) -> bool {
        self.state == "up" || self.state == "off" || ["denied", "missing", "signin"].contains(&self.why.as_str())
    }
}
struct Running {
    way: Way,
    news: watch::Receiver<News>,
    /// Closed, the program ends.
    _input: ChildStdin,
    started: Instant,
    used: Instant,
}
impl Running {
    fn is_for(&self, w: &Way) -> bool {
        let r = &self.way;
        (r.kind, &r.file, &r.user, &r.word) == (w.kind, &w.file, &w.user, &w.word)
    }
    /// Ended by itself: tried again after a while, a long one if the answer would be the same.
    fn worth(&self) -> bool {
        let n = self.news.borrow();
        let pause = if n.why == "config" || n.why == "auth" { 600 } else { 20 };
        n.state != "off" || self.started.elapsed() < Duration::from_secs(pause)
    }
}
/// The one in use and, for a moment, one being tried.
static RUNNING: Mutex<Vec<Running>> = Mutex::new(vec![]);
const LEFT: Duration = Duration::from_secs(120);
static STORE: OnceLock<Arc<Store>> = OnceLock::new();

/// Where who this device is for ZeroTier is kept.
pub fn remember(s: Arc<Store>) {
    let _ = STORE.set(s);
}
fn program() -> PathBuf {
    if cfg!(debug_assertions)
        && let Some(p) = std::env::var_os("POSTA_TUNNEL")
    {
        return p.into();
    }
    let here = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf())).unwrap_or_default();
    let name = format!("posta-tunnel{}", std::env::consts::EXE_SUFFIX);
    // The packages of Linux keep it out of the commands of the system.
    [here.join(&name), here.join("../lib/posta-app").join(&name)]
        .into_iter()
        .find(|p| p.is_file())
        .unwrap_or_else(|| here.join(name))
}
fn start(w: &Way) -> std::io::Result<Running> {
    let mut c = Command::new(program());
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        // No black window.
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    }
    let mut child = c.spawn()?;
    let (mut input, output) = (child.stdin.take().expect("ingresso"), child.stdout.take().expect("uscita"));
    let keep = if w.kind == ZEROTIER { STORE.get().and_then(|s| s.device()) } else { None };
    let first = serde_json::json!({
        "kind": crate::way::KINDS[w.kind],
        "config": w.file,
        "user": w.user,
        "word": w.word,
        "keep": keep.unwrap_or_default(),
    });
    writeln!(input, "{first}")?;
    let (tell, news) = watch::channel(News::default());
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            let Ok(s) = serde_json::from_str::<Said>(&line) else { continue };
            if !s.detail.is_empty() {
                eprintln!("posta-tunnel: {} {}", s.why, s.detail)
            }
            if !s.keep.is_empty()
                && let Some(x) = STORE.get()
            {
                x.put_device(s.keep.clone())
            }
            tell.send_modify(|n| {
                if s.port > 0 {
                    n.door = Some(Way { kind: 2, host: "127.0.0.1".into(), port: s.port, user: s.user, word: s.word, ..Way::default() })
                }
                if !s.node.is_empty() {
                    n.node = s.node
                }
                if !s.state.is_empty() {
                    (n.state, n.why) = (s.state, s.why)
                }
            })
        }
        let _ = child.wait();
        tell.send_modify(|n| {
            if n.state != "off" {
                (n.state, n.why) = ("off".into(), "other".into())
            }
        })
    });
    let now = Instant::now();
    Ok(Running { way: w.clone(), news, _input: input, started: now, used: now })
}
/// The one already there for `w`, or a new one.
fn of(w: &Way) -> Result<watch::Receiver<News>, String> {
    let mut all = RUNNING.lock().unwrap();
    all.retain(|r| if r.is_for(w) { r.worth() } else { r.used.elapsed() < LEFT });
    if let Some(r) = all.iter_mut().find(|r| r.is_for(w)) {
        r.used = Instant::now();
        return Ok(r.news.clone());
    }
    let r = start(w).map_err(|e| {
        eprintln!("posta-tunnel: {e}");
        explain(w.kind, &News::default())
    })?;
    let news = r.news.clone();
    all.push(r);
    Ok(news)
}
/// Those nobody uses any more; with `now`, `w` too: it's tried from the start.
pub fn let_go(w: &Way, now: bool) {
    RUNNING.lock().unwrap().retain(|r| if r.is_for(w) { !now } else { r.used.elapsed() < LEFT })
}
/// The door of the tunnel, as soon as there is one: what goes in waits there for the network.
pub async fn door(w: &Way) -> Result<Way, String> {
    let mut news = of(w)?;
    let n = timeout(Duration::from_secs(10), news.wait_for(|n| n.door.is_some() || n.state == "off")).await;
    let n = match n {
        Ok(Ok(n)) => n.clone(),
        _ => News::default(),
    };
    n.door.clone().filter(|_| n.state != "off").ok_or_else(|| explain(w.kind, &n))
}
/// Waits until the private network is there, otherwise says why it isn't.
pub async fn up(w: &Way) -> Result<Way, String> {
    let mut news = of(w)?;
    let _ = timeout(Duration::from_secs(40), news.wait_for(News::settled)).await;
    let n = news.borrow().clone();
    n.door.clone().filter(|_| n.state == "up").ok_or_else(|| explain(w.kind, &n))
}
/// Why the one in use isn't working, for who finds the server silent.
pub fn trouble() -> Option<String> {
    let all = RUNNING.lock().unwrap();
    let r = all.iter().max_by_key(|r| r.used)?;
    let n = r.news.borrow();
    Some(if n.state == "up" { far() } else { explain(r.way.kind, &n) })
}
pub fn far() -> String {
    tr!("La rete privata è collegata, ma il server di Posta non risponde da lì.")
}
/// How the tunnel of `w` stands, and the code of this device in ZeroTier once it is known. Nothing is started.
pub fn now(w: &Way) -> Option<(String, String)> {
    let all = RUNNING.lock().unwrap();
    let r = all.iter().find(|r| r.is_for(w))?;
    let n = r.news.borrow();
    Some((if n.state == "up" { tr!("La rete privata è collegata.") } else { explain(w.kind, &n) }, n.node.clone()))
}
fn explain(kind: usize, n: &News) -> String {
    match n.why.as_str() {
        "config" if kind == ZEROTIER => tr!("Il codice della rete ZeroTier ha 16 caratteri, cifre e lettere dalla a alla f."),
        "config" => tr!("Il file non va bene per {0}. Scaricalo di nuovo dal tuo server.", NAMES[kind]),
        "auth" => tr!("OpenVPN non accetta il nome utente o la password."),
        "denied" => tr!("Autorizza questo dispositivo nel pannello di ZeroTier, poi riprova. Il suo codice è {0}.", n.node),
        "missing" => tr!("Questa rete ZeroTier non esiste. Controlla il codice."),
        "signin" => tr!("Questa rete ZeroTier chiede un accesso dal browser, che qui non si può fare."),
        "address" => tr!("La rete ZeroTier non ha dato un indirizzo a questo dispositivo: assegnalo nel pannello."),
        _ if n.state.is_empty() || n.why == "other" => tr!("{0} non si è avviato. Riprova.", NAMES[kind]),
        _ => tr!("{0} non si collega. Controlla la rete e che dall'altra parte sia acceso.", NAMES[kind]),
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    /// A pretend engine: the file says what to answer. What matters here is who starts it, listens and lets it go.
    #[tokio::test]
    async fn starts_it_listens_and_lets_go() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("posta-tunnel-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("engine");
        let ended = d.join("ended");
        let script = r#"#!/bin/sh
read -r start
case "$start" in
  *'"user":"negato"'*) echo '{"node":"abcdef1234","keep":"chi sono"}'; echo '{"port":5,"user":"u","word":"p","state":"wait"}'; echo '{"state":"wait","why":"denied"}';;
  *'"user":"sbagliato"'*) echo '{"state":"off","why":"auth"}'; exit 1;;
  *'"user":"morto"'*) exit 3;;
  *) echo 'rumore'; echo '{"port":7,"user":"u","word":"p","state":"wait"}'; sleep 0.3; echo '{"state":"up"}';;
esac
while read -r x; do :; done
echo >> ENDED
"#;
        std::fs::write(&p, script.replace("ENDED", ended.to_str().unwrap())).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o700)).unwrap();
        unsafe { std::env::set_var("POSTA_TUNNEL", &p) }
        let way = |kind: usize, user: &str| Way { kind, file: "x".into(), user: user.into(), ..Way::default() };

        let good = way(WIREGUARD, "");
        let waiting = door(&good).await.unwrap();
        assert!((waiting.kind, waiting.port, waiting.word.as_str()) == (2, 7, "p"));
        assert!(up(&good).await.unwrap() == waiting, "sempre lo stesso");
        assert!(now(&good).unwrap().0.contains("collegata") && trouble().unwrap().contains("non risponde da lì"));
        // One more way to go straight isn't another tunnel.
        assert!(up(&Way { or_straight: true, ..good.clone() }).await.is_ok() && RUNNING.lock().unwrap().len() == 1);

        let out = way(ZEROTIER, "negato");
        assert!(up(&out).await.err().unwrap().contains("abcdef1234"));
        assert!(door(&out).await.is_ok(), "la porta c'è: si aspetta di essere autorizzati");
        assert_eq!(now(&out).unwrap().1, "abcdef1234");
        assert!(up(&way(OPENVPN, "sbagliato")).await.err().unwrap().contains("non accetta"));
        assert!(door(&way(OPENVPN, "sbagliato")).await.is_err(), "non si insiste con la password sbagliata");
        assert!(up(&way(WIREGUARD, "morto")).await.err().unwrap().contains("non si è avviato"));

        let_go(&good, false);
        assert!(now(&good).is_some());
        let_go(&good, true);
        assert!(now(&good).is_none());
        for _ in 0..50 {
            if ended.exists() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await
        }
        assert!(ended.exists(), "lasciato andare, finisce");
        RUNNING.lock().unwrap().clear();
        let _ = std::fs::remove_dir_all(d);
    }
}
