// Installer per Windows creato e firmato su Linux: Posta.exe → firma → NSIS → firma.
// `compila` si ferma al programma, `impacchetta` firma e crea l'installer: su GitHub chi compila non vede le chiavi. Senza niente fa tutto.
// Prima serve un compilatore C per lo stesso sistema nel PATH, per esempio llvm-mingw. La firma è fatta in casa: Windows avvisa comunque alla prima apertura.
import { execFileSync } from 'node:child_process'
import { randomBytes } from 'node:crypto'
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { anonimi, canale, STRUMENTI, versione as leggi } from './canale.mjs'
const A = resolve(import.meta.dirname, '../app'), U = resolve(A, '../uscita'), F = join(A, 'firma'), T = 'x86_64-pc-windows-gnullvm'
const JSIGN = process.env.POSTA_JSIGN ?? join(STRUMENTI, 'jsign.jar'), JDK = process.env.POSTA_JDK ?? join(STRUMENTI, 'android/jdk')
const run = (c, a, o = {}) => execFileSync(c, a, { stdio: 'inherit', cwd: A, ...o })
const versione = leggi('windows'), solo = process.argv[2], C = join(U, 'compilato'), programma = join(C, 'Posta.exe'), loader = join(C, 'WebView2Loader.dll')
if (solo !== 'impacchetta') {
run('cargo', ['build', '--release', '--locked', '-j2', '--target', T], { env: { ...process.env, ...canale(), CARGO_ENCODED_RUSTFLAGS: anonimi() } })
const reg = join(process.env.CARGO_HOME ?? join(homedir(), '.cargo'), 'registry/src'), wv = readFileSync(join(A, 'Cargo.lock'), 'utf8').match(/name = "webview2-com-sys"\nversion = "([^"]+)"/)[1]
const dll = readdirSync(reg).map(d => join(reg, d, `webview2-com-sys-${wv}/x64/WebView2Loader.dll`)).find(existsSync)
if (!dll) throw new Error('Manca WebView2Loader.dll')
mkdirSync(C, { recursive: true }); copyFileSync(dll, loader); copyFileSync(join(process.env.CARGO_TARGET_DIR ?? join(A, 'target'), T, 'release/Posta.exe'), programma)
}
if (solo !== 'compila') {
const ks = join(F, 'posta-windows.p12'), pw = join(F, 'password.txt')
if (!existsSync(ks)) {
  if (process.env.CI) throw new Error('Manca la chiave in app/firma')
  mkdirSync(F, { recursive: true, mode: 0o700 }); writeFileSync(pw, randomBytes(24).toString('hex'), { mode: 0o600 })
  run(join(JDK, 'bin/keytool'), ['-genkeypair', '-keystore', ks, '-storetype', 'PKCS12', '-storepass:file', pw, '-alias', 'posta', '-keyalg', 'RSA', '-keysize', '4096', '-sigalg', 'SHA384withRSA', '-validity', '3650', '-dname', 'CN=Posta', '-ext', 'bc:c=ca:false', '-ext', 'ku:c=digitalSignature', '-ext', 'eku:c=codeSigning']); chmodSync(ks, 0o600)
}
const O = mkdtempSync(join(tmpdir(), 'posta-win-'))
try {
  const firma = join(O, 'firma.sh'), q = s => `'${s.replaceAll("'", "'\\''")}'`
  writeFileSync(firma, `#!/bin/sh\nexec ${q(join(JDK, 'bin/java'))} -jar ${q(JSIGN)} --keystore ${q(ks)} --storetype PKCS12 --storepass ${q('file:' + pw)} --alias posta --alg SHA-256 --name Posta --quiet "$1"\n`, { mode: 0o700 })
  const exe = join(O, 'Posta.exe'), setup = join(U, `Posta-${versione}-installa.exe`)
  copyFileSync(programma, exe); run(firma, [exe])
  run('makensis', ['-V2', '-WX', `-DVERSION=${versione}`, `-DOUTPUT=${setup}`, `-DPROGRAM=${exe}`, `-DLOADER=${loader}`, `-DSIGN=${firma}`, 'packaging/setup.nsi']); run(firma, [setup])
  console.log(setup)
} finally { rmSync(O, { recursive: true, force: true }) }
}
