<div align="center">

<img src="docs/icon.svg" width="96" alt="">

# Posta for Windows and Linux

**Personal email on your own server, in a small desktop app.**

[![Latest release](https://img.shields.io/github/v/release/andrea1999-wq/posta-windows?label=release&color=0a64f0)](https://github.com/andrea1999-wq/posta-windows/releases/latest)
[![Build](https://github.com/andrea1999-wq/posta-windows/actions/workflows/release.yml/badge.svg)](https://github.com/andrea1999-wq/posta-windows/actions/workflows/release.yml)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4)
![Linux](https://img.shields.io/badge/Linux-deb%20%C2%B7%20rpm%20%C2%B7%20Arch%20%C2%B7%20AppImage-f2b705)
![Rust](https://img.shields.io/badge/app-Rust%20%C2%B7%20Slint-b7410e)
![English, German, Italian](https://img.shields.io/badge/languages-EN%20%C2%B7%20DE%20%C2%B7%20IT-2e7d32)
[![AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-lightgrey)](LICENSE)

**English** · [Italiano](#posta-per-windows-e-linux)

<img src="docs/desktop.png" width="840" alt="All mailboxes with an open conversation">

<img src="docs/dark.png" width="415" alt="The dark look"> <img src="docs/calendar.png" width="415" alt="The calendar">

<sub>The mail in the pictures is invented.</sub>

</div>

## Install

You need a Posta server: the app does nothing without one ([how to install it](https://github.com/andrea1999-wq/posta-webui#installation)). 64-bit, no administrator rights.

- **Windows 10 and 11**: **[download the installer](https://github.com/andrea1999-wq/posta-windows/releases/latest)**, open it and type the address of your server. The signature is self-made, so SmartScreen warns the first time.
- **Linux** (Ubuntu 22.04, Debian 12 or newer): from the [same page](https://github.com/andrea1999-wq/posta-windows/releases/latest) take the `.deb`, the `.rpm` or the Arch package and open it with your software installer. For the others there is the `.AppImage`: make it executable (`chmod +x Posta-*.AppImage`) and open it; it updates itself if it is in a folder you can write to.

From version 0.37 or earlier you sign in again once: the app is new.

| The family | |
|---|---|
| [posta-webui](https://github.com/andrea1999-wq/posta-webui) | server and interface, with the installation guide |
| **posta-windows** | the app for Windows and Linux (this one) · [download](https://github.com/andrea1999-wq/posta-windows/releases/latest) |
| [posta-android](https://github.com/andrea1999-wq/posta-android) | the app for Android · [download](https://github.com/andrea1999-wq/posta-android/releases/latest) |
| [posta-ios](https://github.com/andrea1999-wq/posta-ios) | the version for iPhone and iPad: from Safari to the Home Screen · [how to install it](https://github.com/andrea1999-wq/posta-ios#install) |

## What it does

A native app: it draws its own screens and gets only the data from your server. It has [everything Posta does](https://github.com/andrea1999-wq/posta-webui#everything-it-does); passkeys, registration and accepting an invitation to the server go through the browser. It adds:

| | |
|---|---|
| 🔔 **Notifications** | straight from your server, also with the window closed: it stays next to the clock and can start with the PC |
| ✉️ **Email links** | Posta can be the default program: an address clicked anywhere opens a new message (Settings → This computer) |
| 🔒 **Lock** | with Windows Hello, after five minutes without use (Windows only) |
| 🔄 **Updates** | from this page, while its window is closed; it installs only what is signed with this project's key |
| ✈️ **Without the server** | the messages of the last 90 days, encrypted on the PC, to read and search; how much space they take is in Settings → Reading |
| 🌐 **Private networks** | WireGuard, OpenVPN, ZeroTier or a proxy inside the app, for a server closed to the internet: nothing else to install, and only Posta goes through it ([how](tunnel/README.md)) |
| 🛡️ **Private** | no address, account or key inside; a self-made certificate is accepted only after you compare its fingerprint |
| 🪶 **Small** | Rust with Slint. The system's web component (WebView2, WebKitGTK) only shows the text of the messages, with scripts turned off |

## Building your own

On Linux, with Node, Rust, a JDK 21 (`JAVA_HOME`, only to sign the installer) and `makensis`. The AppImage also needs, on Debian and Ubuntu,
`libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libfontconfig-dev librsvg2-dev libxkbcommon-x11-0 desktop-file-utils patchelf file`:

    scripts/strumenti.sh compilatore   # llvm-mingw, then follow the line it prints
    scripts/strumenti.sh firma         # Jsign
    tunnel/build.sh windows            # the private networks, with Go; "linux" for Linux
    node scripts/windows.mjs           # uscita/Posta-…-setup.exe
    node scripts/linux.mjs             # uscita/: AppImage, deb, rpm, Arch

On GitHub the workflow *Versione* does the same when you push a `vX.Y.Z` tag equal to the version in `package.json`. The first job compiles
and never sees a key; only the second one signs. A fork needs its own keys, and its apps look for updates in the fork:

- variable `CHIAVE_PUBBLICA`: the public update key (how to create the pair: top of `scripts/avviso.mjs`);
- environment `pubblicazione`, limited to `v*` tags, with the secrets `CHIAVE_AGGIORNAMENTI` (the private one, PEM), `WINDOWS_P12` (keystore in base64)
  and `WINDOWS_PASSWORD`.

Without a key in `app/firma/`, building on your own PC creates one: keep it safe.

## License

AGPL-3.0. Part of [Posta](https://github.com/andrea1999-wq/posta-webui), derived from [Ratatoskr](https://github.com/magnuspihl/Ratatoskr).
This app, the search filters, the recent searches, part of the fraud check and the adjustable interface size come from the work of [vinciraia99](https://github.com/vinciraia99), who maintains [a version of their own](https://github.com/vinciraia99/posta-webui).
Found a security problem? [Report it privately](https://github.com/andrea1999-wq/posta-webui/security/advisories/new).

---

<div align="center">

<img src="docs/icon.svg" width="96" alt="">

# Posta per Windows e Linux

**La posta personale sul proprio server, in una piccola app per PC.**

[![Latest release](https://img.shields.io/github/v/release/andrea1999-wq/posta-windows?label=release&color=0a64f0)](https://github.com/andrea1999-wq/posta-windows/releases/latest)
[![Build](https://github.com/andrea1999-wq/posta-windows/actions/workflows/release.yml/badge.svg)](https://github.com/andrea1999-wq/posta-windows/actions/workflows/release.yml)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%C2%B7%2011-0078d4)
![Linux](https://img.shields.io/badge/Linux-deb%20%C2%B7%20rpm%20%C2%B7%20Arch%20%C2%B7%20AppImage-f2b705)
![Rust](https://img.shields.io/badge/app-Rust%20%C2%B7%20Slint-b7410e)
![English, German, Italian](https://img.shields.io/badge/languages-EN%20%C2%B7%20DE%20%C2%B7%20IT-2e7d32)
[![AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-lightgrey)](LICENSE)

[English](#posta-for-windows-and-linux) · **Italiano**

<img src="docs/desktop.png" width="840" alt="Tutte le caselle con una conversazione aperta">

<img src="docs/dark.png" width="415" alt="L’aspetto scuro"> <img src="docs/calendar.png" width="415" alt="Il calendario">

<sub>La posta nelle immagini è inventata.</sub>

</div>

## Installazione

Serve un server di Posta: senza, l'app non fa nulla ([come si installa](https://github.com/andrea1999-wq/posta-webui#installazione)). A 64 bit, senza permessi di amministratore.

- **Windows 10 e 11**: **[scarica l'installer](https://github.com/andrea1999-wq/posta-windows/releases/latest)**, aprilo e scrivi l'indirizzo del tuo server. La firma è fatta in casa, quindi SmartScreen avvisa la prima volta.
- **Linux** (Ubuntu 22.04, Debian 12 o più recenti): dalla [stessa pagina](https://github.com/andrea1999-wq/posta-windows/releases/latest) prendi il pacchetto `.deb`, `.rpm` o Arch e aprilo con il programma che installa le app. Per gli altri c'è l'`.AppImage`: rendila eseguibile (`chmod +x Posta-*.AppImage`) e aprila; si aggiorna da sola se sta in una cartella in cui puoi scrivere.

Dalla versione 0.37 o precedenti si rifà l'accesso una volta: l'app è nuova.

| La famiglia | |
|---|---|
| [posta-webui](https://github.com/andrea1999-wq/posta-webui) | server e interfaccia, con la guida all’installazione |
| **posta-windows** | l’app per Windows e Linux (questo) · [scarica](https://github.com/andrea1999-wq/posta-windows/releases/latest) |
| [posta-android](https://github.com/andrea1999-wq/posta-android) | l’app per Android · [scarica](https://github.com/andrea1999-wq/posta-android/releases/latest) |
| [posta-ios](https://github.com/andrea1999-wq/posta-ios) | la versione per iPhone e iPad: da Safari alla schermata Home · [come si installa](https://github.com/andrea1999-wq/posta-ios#installazione) |

## Che cosa fa

Un'app nativa: disegna da sé le sue schermate e prende dal server solo i dati. Ha [tutto quello che fa Posta](https://github.com/andrea1999-wq/posta-webui#tutto-quello-che-fa); passkey, registrazione e inviti al server si aprono nel browser. In più:

| | |
|---|---|
| 🔔 **Avvisi** | direttamente dal server, anche a finestra chiusa: resta vicino all'orologio e può partire con il PC |
| ✉️ **Link agli indirizzi** | Posta può essere il programma predefinito: un clic su un indirizzo, ovunque, apre un nuovo messaggio (Impostazioni → Questo computer) |
| 🔒 **Blocco** | con Windows Hello, dopo cinque minuti senza usarla (solo su Windows) |
| 🔄 **Aggiornamenti** | da questa pagina, a finestra chiusa; installa solo ciò che è firmato con la chiave di questo progetto |
| ✈️ **Senza server** | i messaggi degli ultimi 90 giorni, cifrati sul PC, da leggere e cercare; quanto spazio occupano si sceglie in Impostazioni → Lettura |
| 🌐 **Reti private** | WireGuard, OpenVPN, ZeroTier o un proxy dentro l'app, per un server chiuso a internet: niente altro da installare, e ci passa solo Posta ([come](tunnel/README.md)) |
| 🛡️ **Privata** | dentro non ci sono indirizzi, account né chiavi; un certificato fatto in casa si accetta solo dopo averne confrontato l'impronta |
| 🪶 **Piccola** | Rust con Slint. Il componente web del sistema (WebView2, WebKitGTK) mostra solo il testo dei messaggi, con i programmi spenti |

## Compilarla da sé

Su Linux, con Node, Rust, un JDK 21 (`JAVA_HOME`, solo per firmare l'installer) e `makensis`. Per l'AppImage servono anche, su Debian e Ubuntu,
`libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libfontconfig-dev librsvg2-dev libxkbcommon-x11-0 desktop-file-utils patchelf file`:

    scripts/strumenti.sh compilatore   # llvm-mingw, poi si segue la riga che scrive
    scripts/strumenti.sh firma         # Jsign
    tunnel/build.sh windows            # le reti private, con Go; "linux" per Linux
    node scripts/windows.mjs           # uscita/Posta-…-setup.exe
    node scripts/linux.mjs             # uscita/: AppImage, deb, rpm, Arch

Su GitHub lo fa il flusso *Versione* quando si spinge un'etichetta `vX.Y.Z` uguale alla versione in `package.json`. Il primo passaggio compila
e non vede mai le chiavi; solo il secondo firma. A una copia del repo servono chiavi proprie, e le sue app cercano lì gli aggiornamenti:

- variabile `CHIAVE_PUBBLICA`: la chiave pubblica degli aggiornamenti (come si crea la coppia: in cima a `scripts/avviso.mjs`);
- ambiente `pubblicazione`, limitato alle etichette `v*`, con i segreti `CHIAVE_AGGIORNAMENTI` (quella privata, PEM), `WINDOWS_P12` (l'archivio in
  base64) e `WINDOWS_PASSWORD`.

Senza una chiave in `app/firma/`, compilando sul proprio PC se ne crea una: va conservata.

## Licenza

AGPL-3.0. Fa parte di [Posta](https://github.com/andrea1999-wq/posta-webui), derivata da [Ratatoskr](https://github.com/magnuspihl/Ratatoskr).
Quest’app, i filtri e le ultime ricerche, parte del controllo antitruffa e la dimensione dell’interfaccia vengono dal lavoro di [vinciraia99](https://github.com/vinciraia99), che mantiene [una propria versione](https://github.com/vinciraia99/posta-webui).
Un problema di sicurezza? [Segnalazione privata](https://github.com/andrea1999-wq/posta-webui/security/advisories/new).
