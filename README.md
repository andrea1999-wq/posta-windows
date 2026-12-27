<div align="center">

<img src="icons/icon.png" width="96" alt="">

# Posta for PC

Personal email on your own server, in a native app for Windows and Linux.

**English** · [Italiano](#posta-per-pc)

</div>

> [!NOTE]
> **Derived from [andrea1999-wq/posta-windows](https://github.com/andrea1999-wq/posta-windows)**, by [andrea1999-wq](https://github.com/andrea1999-wq), and rewritten from scratch. It is maintained separately and not endorsed by the original author. The two can be installed side by side.

## Install

You need a [Posta server](https://github.com/andrea1999-wq/posta-api): the app does nothing without one.

- **Windows 10 or 11 (64-bit)**: run `PostaPC-…-installa.exe`. It installs for you only, without administrator rights. Windows may say the app is not recognised, because it isn't signed with a paid certificate: "More info", "Run anyway".
- **Linux (64-bit)**: make `PostaPC-…-x86_64.AppImage` executable and open it.

Then type the address of your server.

## What it does

- All mailboxes together, conversations, folders, categories, search with filters and history.
- Writing with formatting, signatures, attachments, drafts, scheduled send and undo. Files too big for an email go to your Google Drive or OneDrive.
- Calendar, subscriptions, read receipts, all of Posta's settings.
- It stays next to the clock and notifies you of new mail. On Windows it can ask for Windows Hello.
- Private: messages are shown in a page without scripts and without network; what is kept on disk is encrypted.

## Build it

With Rust, on Windows or on Linux with `libwebkit2gtk-4.1-dev`, `libxdo-dev` and `libfontconfig-dev`:

```sh
cargo test
cargo build --release
```

`python3 prove/finto.py` starts a pretend server with invented mail on `http://localhost:8099`.

---

# Posta per PC

Email personale sul tuo server, in un'app nativa per Windows e Linux.

> [!NOTE]
> **Derivata da [andrea1999-wq/posta-windows](https://github.com/andrea1999-wq/posta-windows)**, di [andrea1999-wq](https://github.com/andrea1999-wq), e riscritta da zero. È mantenuta a parte, senza l'approvazione dell'autore originale. Le due si possono installare insieme.

## Installare

Serve un [server Posta](https://github.com/andrea1999-wq/posta-api): senza, l'app non fa niente.

- **Windows 10 o 11 (64 bit)**: apri `PostaPC-…-installa.exe`. Si installa solo per te, senza permessi da amministratore. Windows può dire che l'app non è riconosciuta, perché non è firmata con un certificato a pagamento: «Ulteriori informazioni», «Esegui comunque».
- **Linux (64 bit)**: rendi eseguibile `PostaPC-…-x86_64.AppImage` e aprilo.

Poi scrivi l'indirizzo del tuo server.

## Che cosa fa

- Tutte le caselle insieme, conversazioni, cartelle, categorie, ricerca con filtri e cronologia.
- Scrittura con formattazione, firme, allegati, bozze, invio programmato e annullabile. I file troppo grandi per una mail vanno sul tuo Google Drive o OneDrive.
- Calendario, iscrizioni, pixel di lettura, tutte le impostazioni di Posta.
- Resta accanto all'orologio e avvisa della posta nuova. Su Windows può chiedere Windows Hello.
- Privata: i messaggi si vedono in una pagina senza script e senza rete; quello che resta su disco è cifrato.

## Compilare

Con Rust, su Windows o su Linux con `libwebkit2gtk-4.1-dev`, `libxdo-dev` e `libfontconfig-dev`:

```sh
cargo test
cargo build --release
```

`python3 prove/finto.py` avvia un server finto con posta inventata su `http://localhost:8099`.

[AGPL-3.0](LICENSE)
