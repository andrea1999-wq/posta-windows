//! Collegamento al server di Posta. Un certificato fatto in casa si accetta solo dopo che l'utente ne ha
//! visto l'impronta, e da allora valgono quella chiave o un certificato normale.
use base64::{Engine, engine::general_purpose::STANDARD};
use rustls::{ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme, client::{WebPkiServerVerifier, danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier}}, crypto::{CryptoProvider, ring, verify_tls12_signature, verify_tls13_signature}, pki_types::{CertificateDer, ServerName, UnixTime}};
use sha2::{Digest, Sha256};
use std::{sync::{Arc, Mutex}, time::Duration};
use reqwest::Url;

/// Chiave pubblica del certificato: SHA-256 in base64, lo stesso formato che usa Chromium.
pub fn chiave_di(c: &CertificateDer) -> Option<String> { Some(STANDARD.encode(Sha256::digest(webpki::EndEntityCert::try_from(c).ok()?.subject_public_key_info()))) }
/// Impronta del certificato, scritta come la mostrano browser e openssl.
pub fn impronta_di(c: &CertificateDer) -> String { Sha256::digest(c).iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":") }
pub fn chiave_valida(k: &str) -> bool { STANDARD.decode(k).is_ok_and(|b| b.len() == 32) }

#[derive(Debug)]
struct Controllo { normale: Arc<WebPkiServerVerifier>, chiave: Option<String>, visto: Arc<Mutex<Option<CertificateDer<'static>>>>, p: Arc<CryptoProvider> }
impl ServerCertVerifier for Controllo {
    fn verify_server_cert(&self, c: &CertificateDer, altri: &[CertificateDer], nome: &ServerName, ocsp: &[u8], ora: UnixTime) -> Result<ServerCertVerified, Error> {
        *self.visto.lock().unwrap() = Some(c.clone().into_owned());
        // La chiave confermata, oppure un certificato valido per tutti: così si può passare a uno vero senza rifare il collegamento.
        if self.chiave.is_some() && chiave_di(c) == self.chiave { return Ok(ServerCertVerified::assertion()) }
        self.normale.verify_server_cert(c, altri, nome, ocsp, ora)
    }
    // Chi risponde deve anche dimostrare di possedere la chiave: il solo certificato lo può copiare chiunque.
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { verify_tls12_signature(m, c, d, &self.p.signature_verification_algorithms) }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { verify_tls13_signature(m, c, d, &self.p.signature_verification_algorithms) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { self.p.signature_verification_algorithms.supported_schemes() }
}
type Visto = Arc<Mutex<Option<CertificateDer<'static>>>>;
/// Verso il server di Posta: nessun rinvio altrove.
pub fn client(chiave: Option<&str>) -> Result<(reqwest::Client, Visto), String> { crea(chiave, reqwest::redirect::Policy::none()) }
/// Per scaricare gli aggiornamenti: certificati normali, e pochi rinvii purché cifrati (GitHub tiene i file su un altro indirizzo).
pub fn scarica() -> Result<reqwest::Client, String> {
    crea(None, reqwest::redirect::Policy::custom(|a| if a.previous().len() > 5 || a.url().scheme() != "https" { a.error("rinvio non ammesso") } else { a.follow() })).map(|x| x.0)
}
#[allow(deprecated)]
fn crea(chiave: Option<&str>, rinvii: reqwest::redirect::Policy) -> Result<(reqwest::Client, Visto), String> {
    let p = Arc::new(ring::default_provider());
    let radici = Arc::new(RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()));
    let normale = WebPkiServerVerifier::builder_with_provider(radici, p.clone()).build().map_err(|e| e.to_string())?;
    let visto = Visto::default();
    let c = ClientConfig::builder_with_provider(p.clone()).with_safe_default_protocol_versions().map_err(|e| e.to_string())?
        .dangerous().with_custom_certificate_verifier(Arc::new(Controllo { normale, chiave: chiave.map(Into::into), visto: visto.clone(), p })).with_no_client_auth();
    let http = reqwest::Client::builder().tls_backend_preconfigured(c).redirect(rinvii).no_proxy().connect_timeout(Duration::from_secs(12)).build().map_err(|e| e.to_string())?;
    Ok((http, visto))
}

/// "posta.example.com:8443/x" -> https://posta.example.com:8443/ . Senza cifratura solo verso questo stesso computer.
pub fn indirizzo(s: &str) -> Result<Url, String> {
    let s = s.trim();
    let u = Url::parse(&if s.contains("://") { s.to_string() } else { format!("https://{s}") }).map_err(|_| tr!("Indirizzo non valido"))?;
    let casa = matches!(u.host_str(), Some("localhost" | "127.0.0.1"));
    if u.host_str().is_none_or(str::is_empty) || !u.username().is_empty() || u.password().is_some() { return Err(tr!("Indirizzo non valido")) }
    if u.scheme() != "https" && !(u.scheme() == "http" && casa) { return Err(tr!("L'indirizzo deve iniziare con https://: senza cifratura password e posta viaggerebbero in chiaro")) }
    Url::parse(&format!("{}/", u.origin().ascii_serialization())).map_err(|_| tr!("Indirizzo non valido"))
}

#[derive(serde::Serialize, Debug)]
pub struct Certificato { pub impronta: String, pub chiave: String }
/// `Ok(None)` = tutto a posto; `Ok(Some(_))` = certificato da far confermare. Non manda nulla di segreto.
pub async fn prova(u: &Url, chiave: Option<&str>) -> Result<Option<Certificato>, String> {
    let (http, visto) = client(chiave)?;
    match http.get(u.join("auth/methods").unwrap()).timeout(Duration::from_secs(20)).send().await {
        Ok(r) => {
            let v: serde_json::Value = r.text().await.ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            if v["password"].is_boolean() && !v["registration"].is_null() { Ok(None) } else { Err(tr!("A questo indirizzo risponde qualcosa che non è Posta")) }
        }
        Err(_) => match visto.lock().unwrap().as_ref() {
            Some(_) if chiave.is_some() => Err(tr!("Il certificato è cambiato rispetto a quello che hai confermato. Riprova da capo e confronta l'impronta.")),
            Some(c) => Ok(Some(Certificato { impronta: impronta_di(c), chiave: chiave_di(c).ok_or_else(|| tr!("Il certificato del server non è leggibile"))? })),
            None => Err(tr!("Il server non risponde. Controlla l'indirizzo e, se serve, che la VPN sia accesa.")),
        },
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn indirizzi() {
        for (s, a) in [("posta.example.com", "https://posta.example.com/"), (" https://10.0.0.1:8443/x?y#z ", "https://10.0.0.1:8443/"), ("http://localhost:8090", "http://localhost:8090/")] { assert_eq!(indirizzo(s).unwrap().as_str(), a) }
        for s in ["", "http://posta.example.com", "file:///etc/passwd", "javascript:alert(1)", "https://a:b@x.it", "http://localhost.x.it", "https://"] { assert!(indirizzo(s).is_err(), "{s}") }
    }
}
