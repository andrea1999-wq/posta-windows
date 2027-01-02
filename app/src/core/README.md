# Server and data

**English** · [Italiano](#server-e-dati) · [the whole app](../../README.md)

Talking to the server, and what stays on the computer.

| File | What it does |
|---|---|
| `api.rs` | the requests to the server |
| `way.rs` | the way to the server: straight, through a proxy or through a private network |
| `tunnel.rs` | starts and listens to `posta-tunnel`, the private networks inside Posta |
| `net.rs` | the connection, and the certificates accepted |
| `store.rs` | settings of this computer, and the locked sign-in |
| `keyring.rs` | on Linux, the key of the sign-in in the system’s keyring |
| `stash.rs` | messages, lists and pictures already seen, encrypted |
| `language.rs` | the languages, and the macro `tr!` |
| `dates.rs` | dates, in the reader’s own time |

---

# Server e dati

[English](#server-and-data) · **Italiano** · [tutta l’app](../../README.md)

Il dialogo con il server, e ciò che resta sul computer.

| File | Che cosa fa |
|---|---|
| `api.rs` | le richieste al server |
| `way.rs` | la strada per il server: diretta, con un proxy o con una rete privata |
| `tunnel.rs` | accende e ascolta `posta-tunnel`, le reti private dentro Posta |
| `net.rs` | il collegamento, e i certificati accettati |
| `store.rs` | impostazioni di questo computer, e l’accesso sotto chiave |
| `keyring.rs` | su Linux, la chiave dell’accesso nel portachiavi del sistema |
| `stash.rs` | messaggi, elenchi e foto già visti, cifrati |
| `language.rs` | le lingue, e la macro `tr!` |
| `dates.rs` | date, nell’ora di chi legge |
