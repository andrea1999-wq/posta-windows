//! Connection to the Posta server. A home-made certificate is accepted only after the user has seen its fingerprint,
//! and from then on either that key or a normal certificate is valid.
use crate::way::Way;
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::Url;
use rustls::{
    ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
    client::{
        WebPkiServerVerifier,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    crypto::{CryptoProvider, ring, verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use sha2::{Digest, Sha256};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

/// The certificate's public key: SHA-256 in base64, the same format Chromium uses.
pub fn key_of(c: &CertificateDer) -> Option<String> {
    Some(STANDARD.encode(Sha256::digest(webpki::EndEntityCert::try_from(c).ok()?.subject_public_key_info())))
}
/// The certificate's fingerprint, written as browsers and openssl show it.
pub fn fingerprint_of(c: &CertificateDer) -> String {
    Sha256::digest(c).iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}
pub fn valid_key(k: &str) -> bool {
    STANDARD.decode(k).is_ok_and(|b| b.len() == 32)
}

#[derive(Debug)]
struct CertCheck {
    normal: Arc<WebPkiServerVerifier>,
    key: Option<String>,
    seen: Arc<Mutex<Option<CertificateDer<'static>>>>,
    p: Arc<CryptoProvider>,
}
impl ServerCertVerifier for CertCheck {
    fn verify_server_cert(
        &self,
        c: &CertificateDer,
        rest: &[CertificateDer],
        label: &ServerName,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        *self.seen.lock().unwrap() = Some(c.clone().into_owned());
        // The confirmed key, or a certificate valid for everyone: this way one can move to a real one without setting
        // up the connection again.
        if self.key.is_some() && key_of(c) == self.key {
            return Ok(ServerCertVerified::assertion());
        }
        self.normal.verify_server_cert(c, rest, label, ocsp, now)
    }
    // Whoever answers must also prove they own the key: the certificate alone can be copied by anyone.
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &CertificateDer,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &self.p.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.p.signature_verification_algorithms.supported_schemes()
    }
}
type Seen = Arc<Mutex<Option<CertificateDer<'static>>>>;
/// Towards the Posta server: no redirects elsewhere.
pub fn client(key: Option<&str>, way: &Way) -> Result<(reqwest::Client, Seen), String> {
    create(key, reqwest::redirect::Policy::none(), way)
}
/// To download updates: normal certificates, and a few redirects as long as they are encrypted (GitHub keeps the files
/// at another address). Never through the proxy of the server.
pub fn download() -> Result<reqwest::Client, String> {
    create(
        None,
        reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() > 5 || a.url().scheme() != "https" {
                a.error("rinvio non ammesso")
            } else {
                a.follow()
            }
        }),
        &Way::default(),
    )
    .map(|x| x.0)
}
#[allow(deprecated)]
fn create(
    key: Option<&str>,
    redirects: reqwest::redirect::Policy,
    way: &Way,
) -> Result<(reqwest::Client, Seen), String> {
    let p = Arc::new(ring::default_provider());
    let roots = Arc::new(RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()));
    let normal = WebPkiServerVerifier::builder_with_provider(roots, p.clone()).build().map_err(|e| e.to_string())?;
    let seen = Seen::default();
    let c = ClientConfig::builder_with_provider(p.clone())
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(CertCheck {
            normal,
            key: key.map(Into::into),
            seen: seen.clone(),
            p,
        }))
        .with_no_client_auth();
    let mut http = reqwest::Client::builder()
        .tls_backend_preconfigured(c)
        .redirect(redirects)
        .no_proxy()
        // At the door of a private network one also waits for the network itself.
        .connect_timeout(Duration::from_secs(if way.kind == 2 && way.host == "127.0.0.1" { 40 } else { 12 }));
    // After `no_proxy`, which also forgets those given before.
    if let Some(p) = way.proxy()? {
        http = http.proxy(p)
    }
    Ok((http.build().map_err(|e| e.to_string())?, seen))
}

/// "posta.example.com:8443/x" -> https://posta.example.com:8443/ . Without encryption only towards this same computer.
pub fn server_url(s: &str) -> Result<Url, String> {
    let s = s.trim();
    let u = Url::parse(&if s.contains("://") { s.to_string() } else { format!("https://{s}") })
        .map_err(|_| tr!("Indirizzo non valido"))?;
    let home = matches!(u.host_str(), Some("localhost" | "127.0.0.1"));
    if u.host_str().is_none_or(str::is_empty) || !u.username().is_empty() || u.password().is_some() {
        return Err(tr!("Indirizzo non valido"));
    }
    if u.scheme() != "https" && !(u.scheme() == "http" && home) {
        return Err(tr!(
            "L'indirizzo deve iniziare con https://: senza cifratura password e posta viaggerebbero in chiaro"
        ));
    }
    Url::parse(&format!("{}/", u.origin().ascii_serialization())).map_err(|_| tr!("Indirizzo non valido"))
}

#[derive(serde::Serialize, Debug)]
pub struct Certificate {
    #[serde(rename = "impronta")]
    pub fingerprint: String,
    #[serde(rename = "chiave")]
    pub key: String,
}
/// `Ok(None)` = all fine; `Ok(Some(_))` = certificate to be confirmed. It sends nothing secret.
pub async fn try_out(u: &Url, key: Option<&str>, way: &Way) -> Result<Option<Certificate>, String> {
    if !way.or_straight
        && let Some(e) = way.mistake(u).await
    {
        return Err(e);
    }
    let (http, seen) = client(key, &way.clone().to_use(u).await)?;
    match http.get(u.join("auth/methods").unwrap()).timeout(Duration::from_secs(20)).send().await {
        Ok(r) => {
            let v: serde_json::Value =
                r.text().await.ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            if v["password"].is_boolean() && !v["registration"].is_null() {
                Ok(None)
            } else {
                Err(tr!("A questo indirizzo risponde qualcosa che non è Posta"))
            }
        }
        Err(_) => match seen.lock().unwrap().as_ref() {
            Some(_) if key.is_some() => Err(tr!(
                "Il certificato è cambiato rispetto a quello che hai confermato. Riprova da capo e confronta l'impronta."
            )),
            Some(c) => Ok(Some(Certificate {
                fingerprint: fingerprint_of(c),
                key: key_of(c).ok_or_else(|| tr!("Il certificato del server non è leggibile"))?,
            })),
            None => Err(tr!("Il server non risponde. Controlla l'indirizzo e, se serve, che la VPN sia accesa.")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses() {
        for (s, a) in [
            ("posta.example.com", "https://posta.example.com/"),
            (" https://10.0.0.1:8443/x?y#z ", "https://10.0.0.1:8443/"),
            ("http://localhost:8090", "http://localhost:8090/"),
        ] {
            assert_eq!(server_url(s).unwrap().as_str(), a)
        }
        for s in [
            "",
            "http://posta.example.com",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://a:b@x.it",
            "http://localhost.x.it",
            "https://",
        ] {
            assert!(server_url(s).is_err(), "{s}")
        }
    }
    /// The server compresses what it sends, but only to who asks: lists and messages travel a few times lighter.
    #[tokio::test]
    async fn asks_and_reads_compressed() {
        use flate2::{Compression, write::GzEncoder};
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let (mut asked, mut b) = (vec![], [0u8; 4096]);
            while !asked.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = c.read(&mut b).unwrap();
                if n == 0 {
                    break;
                }
                asked.extend_from_slice(&b[..n])
            }
            let mut z = GzEncoder::new(vec![], Compression::default());
            z.write_all(b"{\"ok\":true}").unwrap();
            let z = z.finish().unwrap();
            c.write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-encoding: gzip\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", z.len()).as_bytes()).unwrap();
            c.write_all(&z).unwrap();
            String::from_utf8_lossy(&asked).to_lowercase()
        });
        let (http, _) = client(None, &Way::default()).unwrap();
        let t = http.get(format!("http://127.0.0.1:{port}/api/folders")).send().await.unwrap().text().await.unwrap();
        assert_eq!(t, "{\"ok\":true}");
        assert!(server.join().unwrap().lines().any(|r| r.starts_with("accept-encoding:") && r.contains("gzip")));
    }
}
