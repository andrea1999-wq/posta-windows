Password-protected exports and Italian simplified invoices

- **Protected export**: when exporting a mailbox you can set a password. The ZIP is encrypted with AES-256: Posta asks for the password when importing it, and programs such as 7-Zip can open it too (Windows can't on its own). If you lose the password nobody can recover it. Folder names stay readable.
- **Italian simplified invoice** (FatturaPA simplified, used for small amounts): opens as a readable page like the others, also signed (`.p7m`), with its total.
- **Android, important**: when adding or editing a mailbox, the password was shown in clear text while typing. It is now hidden, as is the Google client secret.
- **Android**: the progress of an import or export could stop updating on screen. Fixed.
- Update both the app and the server.

---

Esportazione protetta da password e fatture semplificate italiane

- **Esportazione protetta**: quando esporti una casella puoi mettere una password. Lo ZIP è cifrato con AES-256: Posta chiede la password quando lo importi, e lo aprono anche programmi come 7-Zip (Windows da solo non ci riesce). Se perdi la password nessuno può recuperarla. I nomi delle cartelle restano leggibili.
- **Fattura semplificata italiana** (la FatturaPA per gli importi piccoli): si apre come pagina leggibile come le altre, anche firmata (`.p7m`), con il suo totale.
- **Android, importante**: aggiungendo o modificando una casella la password si leggeva in chiaro mentre la scrivevi. Ora è coperta, come il segreto del client di Google.
- **Android**: l'avanzamento di un'importazione o esportazione poteva restare fermo sullo schermo. Corretto.
- Vanno aggiornati sia l'app sia il server.
