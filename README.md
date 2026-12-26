# Posta for Windows and Linux

**English** · [Italiano](#posta-per-windows-e-linux)

The desktop app of [Posta](https://github.com/andrea1999-wq/posta-api), personal email on your own server. Windows 10 or 11, or Linux, 64-bit, no administrator rights.

**Linux:** download the `.AppImage` from the [latest release](https://github.com/andrea1999-wq/posta-windows/releases/latest), make it executable (`chmod +x Posta-*.AppImage`) and open it. It needs Ubuntu 22.04, Debian 12 or newer, and updates itself like the Windows app if it is in a folder you can write to.

**Windows: [Download the installer](https://github.com/andrea1999-wq/posta-windows/releases/latest)**, open it and type the address of your server. The signature is self-made,
so SmartScreen warns the first time.

- It contains no address, no account and no key: everything stays on your server.
- Notifications come straight from your server; it stays next to the clock and can start with the PC.
- A self-made certificate is accepted only after you compare its fingerprint. Lock with Windows Hello (Windows only).
- It updates itself from this page while its window is closed, and installs only what is signed with this project's key.
- Rust with Tauri. The Windows installer is about 2 MB, the AppImage about 80 because it carries what it needs to show the pages.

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
Found a security problem? [Report it privately](https://github.com/andrea1999-wq/posta-api/security/advisories/new).

---

# Posta per Windows e Linux

[English](#posta-for-windows-and-linux) · **Italiano**

L'app per PC di [Posta](https://github.com/andrea1999-wq/posta-api), la posta personale sul proprio server. Windows 10 o 11, oppure Linux, a 64 bit, senza permessi di amministratore.

**Linux:** scarica l'`.AppImage` dall'[ultima versione](https://github.com/andrea1999-wq/posta-windows/releases/latest), rendila eseguibile (`chmod +x Posta-*.AppImage`) e aprila. Serve Ubuntu 22.04, Debian 12 o più recenti, e si aggiorna da sola come quella per Windows se sta in una cartella in cui puoi scrivere.

**Windows: [Scarica l'installer](https://github.com/andrea1999-wq/posta-windows/releases/latest)**, aprilo e scrivi l'indirizzo del tuo server. La firma è fatta in casa, quindi
SmartScreen avvisa la prima volta.

- Dentro non ci sono indirizzi, account né chiavi: tutto resta sul proprio server.
- Gli avvisi arrivano direttamente dal server; resta vicino all'orologio e può partire con il PC.
- Un certificato fatto in casa si accetta solo dopo averne confrontato l'impronta. Blocco con Windows Hello (solo su Windows).
- Si aggiorna da sola da questa pagina quando la finestra è chiusa, e installa solo ciò che è firmato con la chiave di questo progetto.
- Rust con Tauri. L'installer per Windows pesa circa 2 MB, l'AppImage circa 80 perché ha dentro ciò che serve per mostrare le pagine.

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
Un problema di sicurezza? [Segnalazione privata](https://github.com/andrea1999-wq/posta-api/security/advisories/new).
