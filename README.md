<div align="center">

<img src="docs/icon.svg" width="96" alt="">

# Posta for Windows and Linux

**Personal email on your own server, in a small desktop app.**

[![Latest release](https://img.shields.io/github/v/release/andrea1999-wq/posta-windows?label=release&color=0a64f0)](https://github.com/andrea1999-wq/posta-windows/releases/latest)
[![Build](https://github.com/andrea1999-wq/posta-windows/actions/workflows/release.yml/badge.svg)](https://github.com/andrea1999-wq/posta-windows/actions/workflows/release.yml)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4)
![Linux](https://img.shields.io/badge/Linux-AppImage-f2b705)
![Rust](https://img.shields.io/badge/app-Rust%20%C2%B7%20Tauri-b7410e)
![English, German, Italian](https://img.shields.io/badge/languages-EN%20%C2%B7%20DE%20%C2%B7%20IT-2e7d32)
[![AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-lightgrey)](LICENSE)

**English** · [Italiano](#posta-per-windows-e-linux)

<img src="docs/desktop.png" width="840" alt="All mailboxes with an open conversation">

<img src="docs/dark.png" width="415" alt="The dark look"> <img src="docs/calendar.png" width="415" alt="The calendar">

<sub>The mail in the pictures is invented.</sub>

</div>

## Install

You need a Posta server: the app does nothing without one ([how to install it](https://github.com/andrea1999-wq/posta-api#installation)). 64-bit, no administrator rights.

- **Windows 10 and 11**: **[download the installer](https://github.com/andrea1999-wq/posta-windows/releases/latest)**, open it and type the address of your server. The signature is self-made, so SmartScreen warns the first time.
- **Linux** (Ubuntu 22.04, Debian 12 or newer): download the `.AppImage` from the [same page](https://github.com/andrea1999-wq/posta-windows/releases/latest), make it executable (`chmod +x Posta-*.AppImage`) and open it. It updates itself if it is in a folder you can write to.

| The family | |
|---|---|
| [posta-api](https://github.com/andrea1999-wq/posta-api) | the server, with the installation guide |
| [posta-webui](https://github.com/andrea1999-wq/posta-webui) | the interface, already included in the server |
| **posta-windows** | the app for Windows and Linux (this one) · [download](https://github.com/andrea1999-wq/posta-windows/releases/latest) |
| [posta-android](https://github.com/andrea1999-wq/posta-android) | the app for Android · [download](https://github.com/andrea1999-wq/posta-android/releases/latest) |
| [posta-ios](https://github.com/andrea1999-wq/posta-ios) | the version for iPhone and iPad: from Safari to the Home Screen · [how to install it](https://github.com/andrea1999-wq/posta-ios#install) |

## What it does

The window shows the pages of your server, so it has [everything Posta does](https://github.com/andrea1999-wq/posta-api#everything-it-does). The app adds:

| | |
|---|---|
| 🔔 **Notifications** | straight from your server, also with the window closed: it stays next to the clock and can start with the PC |
| 🔒 **Lock** | with Windows Hello, after five minutes without use (Windows only) |
| 🔄 **Updates** | from this page, while its window is closed; it installs only what is signed with this project's key |
| 🛡️ **Private** | no address, account or key inside; a self-made certificate is accepted only after you compare its fingerprint |
| 🪶 **Small** | Rust with Tauri: the Windows installer is about 2 MB, the AppImage about 80 because it carries what it needs to show the pages |

## Building your own

On Linux, with Node, Rust, a JDK 21 (`JAVA_HOME`, only to sign the installer) and `makensis`. The AppImage also needs, on Debian and Ubuntu,
`libwebkit2gtk-4.1-dev libayatana-appindicator3-dev libxdo-dev librsvg2-dev libssl-dev patchelf file`:

    scripts/strumenti.sh compilatore   # llvm-mingw, then follow the line it prints
    scripts/strumenti.sh firma         # Jsign
    node scripts/windows.mjs           # uscita/Posta-…-installa.exe
    node scripts/linux.mjs             # uscita/Posta-…-x86_64.AppImage

On GitHub the workflow *Versione* does the same when you push a `vX.Y.Z` tag equal to the version in `package.json`. The first job compiles
and never sees a key; only the second one signs. A fork needs its own keys, and its apps look for updates in the fork:

- variable `CHIAVE_PUBBLICA`: the public update key (how to create the pair: top of `scripts/avviso.mjs`);
- environment `pubblicazione`, limited to `v*` tags, with the secrets `CHIAVE_AGGIORNAMENTI` (the private one, PEM), `WINDOWS_P12` (keystore in base64)
  and `WINDOWS_PASSWORD`.

Without a key in `app/firma/`, building on your own PC creates one: keep it safe. Code comments are in Italian.

## License

AGPL-3.0. Part of [Posta](https://github.com/andrea1999-wq/posta-api), derived from [Ratatoskr](https://github.com/magnuspihl/Ratatoskr).
The search filters, the recent searches, part of the fraud check and the adjustable interface size come from the work of [vinciraia99](https://github.com/vinciraia99), who maintains [a version of their own](https://github.com/vinciraia99/posta-webui).
Found a security problem? [Report it privately](https://github.com/andrea1999-wq/posta-api/security/advisories/new).

---

<div align="center">

<img src="docs/icon.svg" width="96" alt="">

# Posta per Windows e Linux

**La posta personale sul proprio server, in una piccola app per PC.**

[![Latest release](https://img.shields.io/github/v/release/andrea1999-wq/posta-windows?label=release&color=0a64f0)](https://github.com/andrea1999-wq/posta-windows/releases/latest)
[![Build](https://github.com/andrea1999-wq/posta-windows/actions/workflows/release.yml/badge.svg)](https://github.com/andrea1999-wq/posta-windows/actions/workflows/release.yml)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4)
![Linux](https://img.shields.io/badge/Linux-AppImage-f2b705)
![Rust](https://img.shields.io/badge/app-Rust%20%C2%B7%20Tauri-b7410e)
![English, German, Italian](https://img.shields.io/badge/languages-EN%20%C2%B7%20DE%20%C2%B7%20IT-2e7d32)
[![AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-lightgrey)](LICENSE)

[English](#posta-for-windows-and-linux) · **Italiano**

<img src="docs/desktop.png" width="840" alt="Tutte le caselle con una conversazione aperta">

<img src="docs/dark.png" width="415" alt="L’aspetto scuro"> <img src="docs/calendar.png" width="415" alt="Il calendario">

<sub>La posta nelle immagini è inventata.</sub>

</div>

## Installazione

Serve un server di Posta: senza, l'app non fa nulla ([come si installa](https://github.com/andrea1999-wq/posta-api#installazione)). A 64 bit, senza permessi di amministratore.

- **Windows 10 e 11**: **[scarica l'installer](https://github.com/andrea1999-wq/posta-windows/releases/latest)**, aprilo e scrivi l'indirizzo del tuo server. La firma è fatta in casa, quindi SmartScreen avvisa la prima volta.
- **Linux** (Ubuntu 22.04, Debian 12 o più recenti): scarica l'`.AppImage` dalla [stessa pagina](https://github.com/andrea1999-wq/posta-windows/releases/latest), rendila eseguibile (`chmod +x Posta-*.AppImage`) e aprila. Si aggiorna da sola se sta in una cartella in cui puoi scrivere.

| La famiglia | |
|---|---|
| [posta-api](https://github.com/andrea1999-wq/posta-api) | il server, con la guida all’installazione |
| [posta-webui](https://github.com/andrea1999-wq/posta-webui) | l’interfaccia, già compresa nel server |
| **posta-windows** | l’app per Windows e Linux (questo) · [scarica](https://github.com/andrea1999-wq/posta-windows/releases/latest) |
| [posta-android](https://github.com/andrea1999-wq/posta-android) | l’app per Android · [scarica](https://github.com/andrea1999-wq/posta-android/releases/latest) |
| [posta-ios](https://github.com/andrea1999-wq/posta-ios) | la versione per iPhone e iPad: da Safari alla schermata Home · [come si installa](https://github.com/andrea1999-wq/posta-ios#installazione) |

## Che cosa fa

La finestra mostra le pagine del tuo server, quindi ha [tutto quello che fa Posta](https://github.com/andrea1999-wq/posta-api#tutto-quello-che-fa). L'app aggiunge:

| | |
|---|---|
| 🔔 **Avvisi** | direttamente dal server, anche a finestra chiusa: resta vicino all'orologio e può partire con il PC |
| 🔒 **Blocco** | con Windows Hello, dopo cinque minuti senza usarla (solo su Windows) |
| 🔄 **Aggiornamenti** | da questa pagina, a finestra chiusa; installa solo ciò che è firmato con la chiave di questo progetto |
| 🛡️ **Privata** | dentro non ci sono indirizzi, account né chiavi; un certificato fatto in casa si accetta solo dopo averne confrontato l'impronta |
| 🪶 **Piccola** | Rust con Tauri: l'installer per Windows pesa circa 2 MB, l'AppImage circa 80 perché ha dentro ciò che serve per mostrare le pagine |

## Compilarla da sé

Su Linux, con Node, Rust, un JDK 21 (`JAVA_HOME`, solo per firmare l'installer) e `makensis`. Per l'AppImage servono anche, su Debian e Ubuntu,
`libwebkit2gtk-4.1-dev libayatana-appindicator3-dev libxdo-dev librsvg2-dev libssl-dev patchelf file`:

    scripts/strumenti.sh compilatore   # llvm-mingw, poi si segue la riga che scrive
    scripts/strumenti.sh firma         # Jsign
    node scripts/windows.mjs           # uscita/Posta-…-installa.exe
    node scripts/linux.mjs             # uscita/Posta-…-x86_64.AppImage

Su GitHub lo fa il flusso *Versione* quando si spinge un'etichetta `vX.Y.Z` uguale alla versione in `package.json`. Il primo passaggio compila
e non vede mai le chiavi; solo il secondo firma. A una copia del repo servono chiavi proprie, e le sue app cercano lì gli aggiornamenti:

- variabile `CHIAVE_PUBBLICA`: la chiave pubblica degli aggiornamenti (come si crea la coppia: in cima a `scripts/avviso.mjs`);
- ambiente `pubblicazione`, limitato alle etichette `v*`, con i segreti `CHIAVE_AGGIORNAMENTI` (quella privata, PEM), `WINDOWS_P12` (l'archivio in
  base64) e `WINDOWS_PASSWORD`.

Senza una chiave in `app/firma/`, compilando sul proprio PC se ne crea una: va conservata.

## Licenza

AGPL-3.0. Fa parte di [Posta](https://github.com/andrea1999-wq/posta-api), derivata da [Ratatoskr](https://github.com/magnuspihl/Ratatoskr).
I filtri e le ultime ricerche, parte del controllo antitruffa e la dimensione dell’interfaccia vengono dal lavoro di [vinciraia99](https://github.com/vinciraia99), che mantiene [una propria versione](https://github.com/vinciraia99/posta-webui).
Un problema di sicurezza? [Segnalazione privata](https://github.com/andrea1999-wq/posta-api/security/advisories/new).
