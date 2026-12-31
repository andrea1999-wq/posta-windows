//! The files of a mailbox: saved as they come from the server, or sent to it a piece at a time. As web/src/transfer on the site.
use crate::{
    api::{Api, Body, Error, Outcome, escape},
    sheet::{int_of, text_of},
    uploads::{self, Point, piece},
};
use serde_json::{Value, json};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

/// A mailbox can take hours.
const LONG: u64 = 7 * 86_400;
fn fault(e: std::io::Error) -> Error {
    Error::Server { caption: e.to_string(), status: 0, expired: false, code: false }
}

/// On the server, waiting for its password.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrived {
    pub id: String,
    pub name: String,
    pub mailbox: String,
    pub folder: String,
}

/// Downloads the mailbox, or one folder, into `to`. Halfway there is only a ".part" file, which goes away if it stops.
pub async fn export(api: &Api, id: &str, mailbox: &str, folder: &str, password: &str, to: &Path) -> Outcome<()> {
    let mut route = format!("api/export?id={}&accountId={}", escape(id), escape(mailbox));
    if !folder.is_empty() {
        route += &format!("&folder={}", escape(folder))
    }
    // `locked`: without the password the server refuses, rather than leave the file open.
    if !password.is_empty() {
        api.submit("POST", "api/export", json!({"id": id, "password": password})).await?;
        route += "&locked=1"
    }
    let mut part = to.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let r: Outcome<()> = async {
        let mut r = api.open("GET", &route, Body::Nothing, LONG).await?;
        let mut f = std::fs::File::create(&part).map_err(fault)?;
        while let Some(b) = r.chunk().await.map_err(|_| Error::Unreachable)? {
            f.write_all(&b).map_err(fault)?
        }
        f.sync_all().map_err(fault)?;
        drop(f);
        std::fs::rename(&part, to).map_err(fault)
    }
    .await;
    if r.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    r
}
/// Sends the file. None: it was stopped.
pub async fn send(
    api: Arc<Api>,
    f: PathBuf,
    mailbox: String,
    folder: String,
    stop: Arc<AtomicBool>,
    mark: impl Fn(u64),
) -> Outcome<Option<Arrived>> {
    let size = std::fs::metadata(&f).map_err(fault)?.len();
    let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let r = api.submit("POST", "api/import", json!({"name": name, "size": size})).await?;
    let id = text_of(&r, "id").to_string();
    let sent = uploads::submit(
        size,
        int_of(&r, "chunk").max(1) as u64,
        &stop,
        Duration::from_secs(1),
        |from, how_many| {
            let (api, f, id) = (api.clone(), f.clone(), id.clone());
            async move {
                let b = tokio::task::spawn_blocking(move || piece(&f, from, how_many))
                    .await
                    .map_err(|_| Error::Unreachable)?
                    .map_err(fault)?;
                let v: Value = api
                    .open("PUT", &format!("api/import/{}?at={from}", escape(&id)), Body::Byte(b), 600)
                    .await?
                    .text()
                    .await
                    .ok()
                    .and_then(|t| serde_json::from_str(&t).ok())
                    .unwrap_or_default();
                Ok(arrived(int_of(&v, "received").max(0) as u64, size))
            }
        },
        mark,
    )
    .await;
    match sent {
        Ok(Some(_)) => Ok(Some(Arrived { id, name, mailbox, folder })),
        x => {
            throw_away(&api, &id).await;
            x.map(|_| None)
        }
    }
}
/// There is no address at the end, as there is for a drive: it ends when all of it is there.
fn arrived(after: u64, size: u64) -> Point {
    Point { after, link: (after >= size).then(String::new) }
}
/// Starts the import. False: the file has a password, or the one given is wrong; it stays there meanwhile.
pub async fn start(api: &Api, f: &Arrived, password: &str) -> Outcome<bool> {
    let mut v = json!({
        "accountId": f.mailbox,
        "folder": if f.folder.is_empty() { Value::Null } else { f.folder.as_str().into() },
    });
    if !password.is_empty() {
        v["password"] = password.into()
    }
    match api.submit("POST", &format!("api/import/{}", escape(&f.id)), v).await {
        Ok(_) => Ok(true),
        Err(Error::Server { status: 423, .. }) => Ok(false),
        Err(e) => {
            throw_away(api, &f.id).await;
            Err(e)
        }
    }
}
pub async fn throw_away(api: &Api, id: &str) {
    let _ = api.submit("DELETE", &format!("api/import/{}", escape(id)), Value::Null).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn when_it_ends() {
        assert_eq!(
            (arrived(5, 10).link, arrived(10, 10).link, arrived(0, 0).link),
            (None, Some(String::new()), Some(String::new()))
        )
    }
}
