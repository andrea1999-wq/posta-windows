//! How one gets to the server: straight, through a proxy, or through a private network of Posta's own
//! (`tunnel.rs`), so that the server needn't be open to everyone. Only the traffic
//! towards one's own server goes this way, always encrypted up to it: the proxy sees its name and nothing else.
//! The same as `Way.kt` of the Android app.
use crate::tunnel;
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::Url;
use std::{
    io,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

pub const KINDS: [&str; 6] = ["", "http", "socks5", "wireguard", "openvpn", "zerotier"];
/// As they're called on the screen; the first one is translated there.
pub const NAMES: [&str; 6] = ["", "Proxy HTTP", "Proxy SOCKS5", "WireGuard", "OpenVPN", "ZeroTier"];
pub const PORTS: [u16; 3] = [0, 8080, 1080];

#[derive(Clone, PartialEq, Default)]
pub struct Way {
    /// One of `KINDS`; 0: straight.
    pub kind: usize,
    /// For a private network the name of its file, or the code of the network: only to be seen.
    pub host: String,
    pub port: u16,
    pub user: String,
    pub word: String,
    /// What the private network needs: the .conf of WireGuard, the .ovpn of OpenVPN, the code of the network for ZeroTier.
    pub file: String,
    /// With the proxy or the private network out of order, straight to the server instead of stopping.
    pub or_straight: bool,
}
/// The kind of the last connection, when it isn't straight: what to check is another thing then.
static IN_USE: AtomicUsize = AtomicUsize::new(0);
/// What to say if the server is silent and the way there isn't straight.
pub fn trouble() -> Option<String> {
    match IN_USE.load(Ordering::Relaxed) {
        0 => None,
        1 | 2 => Some(tr!("Il server non risponde. Controlla la rete e il proxy, in Impostazioni, Questo computer.")),
        _ => tunnel::trouble(),
    }
}
/// The last look at a proxy: which one, towards where, when, and how it went.
type Look = (Way, String, Instant, bool);
static KNOWN: Mutex<Option<Look>> = Mutex::new(None);

impl Way {
    /// What was typed: "proxy.example.com:1080", "10.0.0.1" or "[fd00::1]:1080".
    pub fn typed(kind: usize, place: &str, user: &str, word: &str, or_straight: bool) -> Result<Way, String> {
        if kind == 0 || kind >= PORTS.len() {
            return Ok(Way::default());
        }
        let wrong = || tr!("Scrivi l'indirizzo del proxy, e la porta se non è la solita: proxy.example.com:{0}", PORTS[kind]);
        let t = place.trim();
        let (host, port) = match t.strip_prefix('[').and_then(|t| t.split_once(']')) {
            Some((h, p)) => (h, p.strip_prefix(':').unwrap_or(p)),
            // More than one colon and no brackets: a long address by itself.
            None if t.matches(':').count() > 1 => (t, ""),
            None => t.split_once(':').unwrap_or((t, "")),
        };
        let port = if port.is_empty() { PORTS[kind] } else { port.parse().map_err(|_| wrong())? };
        if host.is_empty() || port == 0 || host.contains(|c: char| c.is_whitespace() || "/@?#[]".contains(c)) {
            return Err(wrong());
        }
        let user = user.trim();
        Ok(Way {
            kind,
            host: host.into(),
            port,
            user: user.into(),
            word: if user.is_empty() { String::new() } else { word.into() },
            or_straight,
            ..Way::default()
        })
    }
    /// A private network, from its file or its code. The rest of the file is for the engine to judge.
    pub fn private(kind: usize, label: &str, file: &str, user: &str, word: &str, or_straight: bool) -> Result<Way, String> {
        let file = if kind == tunnel::ZEROTIER { label.trim().to_lowercase() } else { file.to_string() };
        let starts = |w: &str| file.lines().any(|l| l.trim_start_matches('\u{feff}').trim_start().starts_with(w));
        match kind {
            tunnel::ZEROTIER if file.len() != 16 || !file.bytes().all(|b| b.is_ascii_hexdigit()) => {
                return Err(tr!("Il codice della rete ZeroTier ha 16 caratteri, cifre e lettere dalla a alla f."));
            }
            tunnel::WIREGUARD if file.is_empty() => return Err(tr!("Scegli il file .conf di WireGuard.")),
            tunnel::OPENVPN if file.is_empty() => return Err(tr!("Scegli il file .ovpn di OpenVPN.")),
            tunnel::WIREGUARD if !starts("[Interface]") => {
                return Err(tr!("Il file non va bene per {0}. Scaricalo di nuovo dal tuo server.", NAMES[kind]));
            }
            tunnel::OPENVPN if !starts("remote ") => {
                return Err(tr!("Il file non va bene per {0}. Scaricalo di nuovo dal tuo server.", NAMES[kind]));
            }
            _ => {}
        }
        let user = if kind == tunnel::OPENVPN { user.trim() } else { "" };
        Ok(Way {
            kind,
            host: if kind == tunnel::ZEROTIER { file.clone() } else { label.into() },
            user: user.into(),
            word: if user.is_empty() { String::new() } else { word.into() },
            file,
            or_straight,
            ..Way::default()
        })
    }
    pub fn is_private(&self) -> bool {
        self.kind >= PORTS.len()
    }
    pub fn is_on(&self) -> bool {
        self.kind != 0
    }
    /// As it's typed.
    pub fn place(&self) -> String {
        match (self.is_on(), self.host.contains(':')) {
            (false, _) => String::new(),
            _ if self.is_private() => self.host.clone(),
            (_, true) => format!("[{}]:{}", self.host, self.port),
            _ => format!("{}:{}", self.host, self.port),
        }
    }
    /// For the connection. With SOCKS5 the name of the server travels as it is: who knows the private network is the proxy.
    pub fn proxy(&self) -> Result<Option<reqwest::Proxy>, String> {
        if !self.is_on() {
            return Ok(None);
        }
        // Through its door only, which is a SOCKS5: never around it.
        if self.is_private() {
            return Err(tunnel::far());
        }
        let scheme = if self.kind == 1 { "http" } else { "socks5h" };
        let wrong = || tr!("Il proxy non risponde. Controlla indirizzo e porta.");
        let mut u = Url::parse(&format!("{scheme}://{}", self.place())).map_err(|_| wrong())?;
        if !self.user.is_empty() {
            u.set_username(&self.user).and_then(|()| u.set_password(Some(&self.word))).map_err(|()| wrong())?
        }
        reqwest::Proxy::all(u.as_str()).map(Some).map_err(|_| wrong())
    }
    /// The one to use now: this, or straight if the proxy is out of order and that was asked for.
    pub async fn to_use(self, server: &Url) -> Way {
        tunnel::let_go(&self, false);
        if self.or_straight && !self.works(server).await {
            IN_USE.store(0, Ordering::Relaxed);
            return Way::default();
        }
        IN_USE.store(self.kind, Ordering::Relaxed);
        if !self.is_private() {
            return self;
        }
        // Without its door nothing leaves: a place where nobody answers, not straight to the server.
        tunnel::door(&self).await.unwrap_or_else(|_| Way { kind: 2, host: "127.0.0.1".into(), ..Way::default() })
    }
    /// Looked at again now and then: a proxy back in order is used again.
    async fn works(&self, server: &Url) -> bool {
        if !self.is_on() {
            return true;
        }
        if let Some((w, u, at, yes)) = &*KNOWN.lock().unwrap()
            && w == self
            && u == server.as_str()
            && at.elapsed() < Duration::from_secs(if *yes { 60 } else { 30 })
        {
            return *yes;
        }
        let yes = self.mistake(server).await.is_none();
        *KNOWN.lock().unwrap() = Some((self.clone(), server.to_string(), Instant::now(), yes));
        yes
    }
    /// Goes as far as the server's door through the proxy: None if it gets there, otherwise why not.
    pub async fn mistake(&self, server: &Url) -> Option<String> {
        if !self.is_on() {
            return None;
        }
        if self.is_private() {
            return match tunnel::up(self).await {
                Ok(door) => Box::pin(door.mistake(server)).await.map(|_| tunnel::far()),
                Err(e) => Some(e),
            };
        }
        let to = server.host_str()?.trim_matches(['[', ']']);
        let door = server.port_or_known_default()?;
        let connect = TcpStream::connect((self.host.as_str(), self.port));
        let Ok(Ok(mut c)) = timeout(Duration::from_secs(8), connect).await else {
            return Some(tr!("Il proxy non risponde. Controlla indirizzo e porta."));
        };
        let talk = async {
            match self.kind {
                1 => self.tunnel(&mut c, to, door).await,
                _ => self.socks(&mut c, to, door).await,
            }
        };
        match timeout(Duration::from_secs(15), talk).await {
            Ok(Ok(Said::Fine)) => None,
            Ok(Ok(Said::Refused)) if self.user.is_empty() => {
                Some(tr!("Il proxy chiede un nome utente e una password."))
            }
            Ok(Ok(Said::Refused)) => Some(tr!("Il proxy non accetta il nome utente o la password.")),
            Ok(Ok(Said::Far)) => Some(tr!("Il proxy risponde, ma non arriva al server di Posta.")),
            _ => Some(tr!("A quell'indirizzo risponde qualcosa che non è un proxy di questo tipo.")),
        }
    }
    async fn tunnel(&self, c: &mut TcpStream, to: &str, door: u16) -> io::Result<Said> {
        let t = if to.contains(':') { format!("[{to}]:{door}") } else { format!("{to}:{door}") };
        let who = if self.user.is_empty() {
            String::new()
        } else {
            format!("Proxy-Authorization: Basic {}\r\n", STANDARD.encode(format!("{}:{}", self.user, self.word)))
        };
        c.write_all(format!("CONNECT {t} HTTP/1.1\r\nHost: {t}\r\n{who}\r\n").as_bytes()).await?;
        let mut line = vec![];
        while line.len() < 200 {
            match c.read_u8().await {
                Ok(b'\n') | Err(_) => break,
                Ok(b) => line.push(b),
            }
        }
        let line = String::from_utf8_lossy(&line);
        let status = line.strip_prefix("HTTP/1.").and_then(|r| r.split(' ').nth(1)).and_then(|n| n.trim().parse().ok());
        Ok(match status {
            Some(200..=299) => Said::Fine,
            Some(407) => Said::Refused,
            Some(0..=65535u16) => Said::Far,
            None => Said::Strange,
        })
    }
    async fn socks(&self, c: &mut TcpStream, to: &str, door: u16) -> io::Result<Said> {
        c.write_all(if self.user.is_empty() { &[5, 1, 0] } else { &[5, 2, 0, 2] }).await?;
        if c.read_u8().await? != 5 {
            return Ok(Said::Strange);
        }
        match c.read_u8().await? {
            0 => {}
            2 if self.user.len() < 256 && self.word.len() < 256 => {
                let (u, p) = (self.user.as_bytes(), self.word.as_bytes());
                c.write_all(&[&[1, u.len() as u8][..], u, &[p.len() as u8], p].concat()).await?;
                c.read_u8().await?;
                if c.read_u8().await? != 0 {
                    return Ok(Said::Refused);
                }
            }
            _ => return Ok(Said::Refused),
        }
        let n = to.as_bytes();
        c.write_all(&[&[5, 1, 0, 3, n.len() as u8][..], n, &door.to_be_bytes()].concat()).await?;
        if c.read_u8().await? != 5 {
            return Ok(Said::Strange);
        }
        Ok(if c.read_u8().await? == 0 { Said::Fine } else { Said::Far })
    }
}
enum Said {
    Fine,
    Refused,
    Far,
    Strange,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::{TcpListener, TcpStream as Plain},
        sync::{Arc, Mutex as Lock},
    };
    const WORD: &str = "se:gr@ta è";

    /// A small proxy with a password that takes every name to `to`, as on a private network; it keeps what was asked.
    fn small(kind: usize, to: Option<u16>) -> (u16, Arc<Lock<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let (port, asked) = (l.local_addr().unwrap().port(), Arc::new(Lock::new(vec![])));
        let list = asked.clone();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let list = list.clone();
                std::thread::spawn(move || serve(kind, c, to, &list));
            }
        });
        (port, asked)
    }
    fn serve(kind: usize, mut c: Plain, to: Option<u16>, list: &Lock<Vec<String>>) -> io::Result<()> {
        let mut take = |n: usize| {
            let mut b = vec![0; n];
            c.read_exact(&mut b).map(|()| b)
        };
        if kind == 1 {
            let mut b = vec![];
            while !b.ends_with(b"\r\n\r\n") {
                b.extend(take(1)?)
            }
            let t = String::from_utf8_lossy(&b).to_string();
            let right = STANDARD.encode(format!("anna:{WORD}"));
            if !t.lines().any(|r| r.to_lowercase().starts_with("proxy-authorization:") && r.ends_with(&right)) {
                return c.write_all(b"HTTP/1.1 407 No\r\nContent-Length: 0\r\n\r\n");
            }
            let target = t.split(' ').nth(1).unwrap_or("").to_string();
            list.lock().unwrap().push(target);
            c.write_all(if to.is_some() { b"HTTP/1.1 200 Ok\r\n\r\n" } else { b"HTTP/1.1 502 No\r\n\r\n" })?;
        } else {
            let n = take(2)?[1];
            if !take(n as usize)?.contains(&2) {
                return c.write_all(&[5, 255]);
            }
            c.write_all(&[5, 2])?;
            let mut take = |n: usize| {
                let mut b = vec![0; n];
                c.read_exact(&mut b).map(|()| b)
            };
            let n = take(2)?[1];
            let u = take(n as usize)?;
            let n = take(1)?[0];
            let p = take(n as usize)?;
            let right = u == b"anna" && p == WORD.as_bytes();
            c.write_all(&[1, !right as u8])?;
            if !right {
                return Ok(());
            }
            let mut take = |n: usize| {
                let mut b = vec![0; n];
                c.read_exact(&mut b).map(|()| b)
            };
            let h = take(5)?;
            assert_eq!(h[3], 3, "il nome, non un indirizzo");
            let name = take(h[4] as usize)?;
            let door = take(2)?;
            let target = format!("{}:{}", String::from_utf8_lossy(&name), u16::from_be_bytes([door[0], door[1]]));
            list.lock().unwrap().push(target);
            c.write_all(&[5, if to.is_some() { 0 } else { 4 }, 0, 1, 0, 0, 0, 0, 0, 0])?;
        }
        let Some(to) = to else { return Ok(()) };
        let mut s = Plain::connect(("127.0.0.1", to))?;
        let (mut a, mut b) = (c.try_clone()?, s.try_clone()?);
        std::thread::spawn(move || {
            let _ = io::copy(&mut a, &mut b);
            b.shutdown(std::net::Shutdown::Write)
        });
        io::copy(&mut s, &mut c)?;
        c.shutdown(std::net::Shutdown::Both)
    }
    /// Answers as Posta does, in the clear: what counts here is the way.
    fn posta() -> u16 {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                std::thread::spawn(move || {
                    let _ = c.read(&mut [0; 4096]);
                    let t = r#"{"password":true,"registration":false}"#;
                    let head = format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", t.len());
                    c.write_all([head.as_bytes(), t.as_bytes()].concat().as_slice())
                });
            }
        });
        port
    }
    fn way(kind: usize, port: u16, word: &str) -> Way {
        Way::typed(kind, &format!("127.0.0.1:{port}"), " anna ", word, false).unwrap()
    }

    #[test]
    fn typed_addresses() {
        let t = |s: &str| Way::typed(2, s, "", "x", false);
        for (s, h, p) in [
            (" proxy.casa:1081 ", "proxy.casa", 1081),
            ("10.0.0.1", "10.0.0.1", 1080),
            ("[fd00::1]:9", "fd00::1", 9),
            ("fd00::1", "fd00::1", 1080),
        ] {
            let w = t(s).unwrap();
            assert_eq!((w.host.as_str(), w.port), (h, p));
            assert!(t(&w.place()).unwrap() == w && w.word.is_empty());
        }
        for s in ["", "a b", "http://a", "a:0", "a:70000", "a:x", "x@a:1"] {
            assert!(t(s).is_err(), "{s}")
        }
        assert!(Way::typed(0, "qualsiasi cosa", "", "", true).unwrap() == Way::default());
        assert_eq!(Way::typed(1, "a", "", "", false).unwrap().port, 8080);
    }
    #[test]
    fn private_networks() {
        let conf = "\u{feff}[Interface]\nPrivateKey = x\n";
        let w = Way::private(3, "casa.conf", conf, "anna", "x", true).unwrap();
        assert!(w.is_private() && w.is_on() && w.or_straight && w.place() == "casa.conf" && w.file == conf);
        assert!(w.user.is_empty() && w.word.is_empty(), "WireGuard non ha una password");
        // Nothing may leave without its door.
        assert!(w.proxy().is_err() && crate::net::client(None, &w).is_err());
        let w = Way::private(4, "casa.ovpn", "client\n  remote vpn.example.com 1194\n", " anna ", WORD, false).unwrap();
        assert_eq!((w.user.as_str(), w.word.as_str()), ("anna", WORD));
        let w = Way::private(5, " 8056C2E21C000001 ", "", "", "", false).unwrap();
        assert_eq!((w.place().as_str(), w.file.as_str()), ("8056c2e21c000001", "8056c2e21c000001"));
        for (kind, label, file) in [(3, "", ""), (3, "a", "client\nremote x"), (4, "", ""), (4, "a", conf), (5, "8056", ""), (5, "8056c2e21c00000g", "")] {
            assert!(Way::private(kind, label, file, "", "", false).is_err(), "{kind} {label}")
        }
    }
    #[tokio::test]
    async fn says_what_is_wrong() {
        let far = Url::parse("https://posta.rete-privata:8443/").unwrap();
        for kind in [1, 2] {
            let (port, asked) = small(kind, None);
            assert!(way(kind, port, WORD).mistake(&far).await.unwrap().contains("non arriva al server"));
            assert_eq!(asked.lock().unwrap()[0], "posta.rete-privata:8443");
            assert!(way(kind, port, "altra").mistake(&far).await.unwrap().contains("non accetta"));
            let nobody = Way { user: String::new(), ..way(kind, port, "") };
            assert!(nobody.mistake(&far).await.unwrap().contains("chiede un nome"));
            let off = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
            assert!(way(kind, off, WORD).mistake(&far).await.unwrap().contains("non risponde"));
            // Stopped: straight only for who asked for it.
            assert!(Way { or_straight: true, ..way(kind, port, WORD) }.to_use(&far).await == Way::default());
            assert!(way(kind, port, WORD).to_use(&far).await.is_on());
        }
    }
    /// A name only the proxy knows: the real connection gets there with either kind, password included.
    #[tokio::test]
    async fn gets_to_the_server() {
        let u = Url::parse("http://posta.rete-privata:8099/").unwrap();
        for kind in [1, 2] {
            let (port, asked) = small(kind, Some(posta()));
            let w = way(kind, port, WORD);
            assert_eq!(w.mistake(&u).await, None);
            let before = asked.lock().unwrap().len();
            // In the clear an HTTP proxy isn't asked for a tunnel: the real server is always encrypted, and that one is tried above.
            if kind == 2 {
                assert!(crate::net::try_out(&u, None, &w).await.unwrap().is_none());
                assert!(asked.lock().unwrap().len() > before);
            }
            let wrong = crate::net::try_out(&u, None, &way(kind, port, "altra")).await.unwrap_err();
            assert!(wrong.contains("non accetta"), "{wrong}");
        }
        // Encrypted, the HTTP proxy is asked for the tunnel with its password: what answers there doesn't speak TLS.
        let (port, asked) = small(1, Some(posta()));
        let s = Url::parse("https://posta.rete-privata:8099/").unwrap();
        let (http, _) = crate::net::client(None, &way(1, port, WORD)).unwrap();
        assert!(http.get(s).send().await.is_err());
        assert_eq!(*asked.lock().unwrap(), ["posta.rete-privata:8099"]);
    }
}
