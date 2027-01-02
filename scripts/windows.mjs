// Windows installer created and signed on Linux: Posta.exe → signature → NSIS → signature.
// `compila` (build) stops at the program, `impacchetta` (package) signs and creates the installer: on GitHub whoever
// builds never sees the keys. With neither, it does everything.
// It first needs a C compiler for the same system in the PATH, for example llvm-mingw. The signature is home-made:
// Windows still warns the first time it is opened.
import { execFileSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { anonymous, channel, TOOLS, versionOf as read } from './canale.mjs';
const A = resolve(import.meta.dirname, '../app'),
  U = resolve(A, '../uscita'),
  F = join(A, 'firma'),
  T = 'x86_64-pc-windows-gnullvm';
const JSIGN = process.env.POSTA_JSIGN ?? join(TOOLS, 'jsign.jar'),
  JDK = process.env.POSTA_JDK ?? join(TOOLS, 'android/jdk');
const run = (c, a, o = {}) => execFileSync(c, a, { stdio: 'inherit', cwd: A, ...o });
const versionOf = read('windows'),
  only = process.argv[2],
  C = join(U, 'compilato'),
  program = join(C, 'Posta.exe'),
  loader = join(C, 'WebView2Loader.dll'),
  tunnel = join(C, 'posta-tunnel.exe');
if (only !== 'impacchetta') {
  run('cargo', ['build', '--release', '--locked', '-j2', '--target', T], {
    env: { ...process.env, ...channel(), CARGO_ENCODED_RUSTFLAGS: anonymous() },
  });
  const reg = join(process.env.CARGO_HOME ?? join(homedir(), '.cargo'), 'registry/src'),
    wv = readFileSync(join(A, 'Cargo.lock'), 'utf8').match(/name = "webview2-com-sys"\nversion = "([^"]+)"/)[1];
  const dll = readdirSync(reg)
    .map((d) => join(reg, d, `webview2-com-sys-${wv}/x64/WebView2Loader.dll`))
    .find(existsSync);
  if (!dll) throw new Error('Manca WebView2Loader.dll');
  mkdirSync(C, { recursive: true });
  copyFileSync(dll, loader);
  // Built before by tunnel/build.sh: the private networks.
  copyFileSync(resolve(A, '../tunnel/out/windows/posta-tunnel.exe'), tunnel);
  copyFileSync(join(process.env.CARGO_TARGET_DIR ?? join(A, 'target'), T, 'release/Posta.exe'), program);
}
if (only !== 'compila') {
  const ks = join(F, 'posta-windows.p12'),
    pw = join(F, 'password.txt');
  if (!existsSync(ks)) {
    if (process.env.CI) throw new Error('Manca la chiave in app/firma');
    mkdirSync(F, { recursive: true, mode: 0o700 });
    writeFileSync(pw, randomBytes(24).toString('hex'), { mode: 0o600 });
    run(join(JDK, 'bin/keytool'), [
      '-genkeypair',
      '-keystore',
      ks,
      '-storetype',
      'PKCS12',
      '-storepass:file',
      pw,
      '-alias',
      'posta',
      '-keyalg',
      'RSA',
      '-keysize',
      '4096',
      '-sigalg',
      'SHA384withRSA',
      '-validity',
      '3650',
      '-dname',
      'CN=Posta',
      '-ext',
      'bc:c=ca:false',
      '-ext',
      'ku:c=digitalSignature',
      '-ext',
      'eku:c=codeSigning',
    ]);
    chmodSync(ks, 0o600);
  }
  const O = mkdtempSync(join(tmpdir(), 'posta-win-'));
  try {
    const signature = join(O, 'firma.sh'),
      q = (s) => `'${s.replaceAll("'", "'\\''")}'`;
    writeFileSync(
      signature,
      `#!/bin/sh\nexec ${q(join(JDK, 'bin/java'))} -jar ${q(JSIGN)} --keystore ${q(ks)} --storetype PKCS12 --storepass ${q('file:' + pw)} --alias posta --alg SHA-256 --name Posta --quiet "$1"\n`,
      { mode: 0o700 },
    );
    const exe = join(O, 'Posta.exe'),
      helper = join(O, 'posta-tunnel.exe'),
      setup = join(U, `Posta-${versionOf}-setup.exe`);
    copyFileSync(program, exe);
    copyFileSync(tunnel, helper);
    run(signature, [exe]);
    run(signature, [helper]);
    run('makensis', [
      '-V2',
      '-WX',
      `-DVERSION=${versionOf}`,
      `-DOUTPUT=${setup}`,
      `-DPROGRAM=${exe}`,
      `-DLOADER=${loader}`,
      `-DTUNNEL=${helper}`,
      `-DSIGN=${signature}`,
      'packaging/setup.nsi',
    ]);
    run(signature, [setup]);
    console.log(setup);
  } finally {
    rmSync(O, { recursive: true, force: true });
  }
}
