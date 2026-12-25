// AppImage per Linux a 64 bit, con dentro ciò che serve per mostrare la posta. Uso: node scripts/linux.mjs   -> uscita/Posta-…-x86_64.AppImage
// Va compilata sul sistema più vecchio che deve farla girare: su GitHub è Ubuntu 22.04.
import { execFileSync } from 'node:child_process'
import { chmodSync, copyFileSync, mkdirSync, readdirSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
import { canale, versione as leggi } from './canale.mjs'
const A = resolve(import.meta.dirname, '../app'), U = resolve(A, '../uscita'), v = leggi(), O = join(process.env.CARGO_TARGET_DIR ?? join(A, 'target'), 'release/bundle/appimage')
// Nel file pubblicato non devono restare i percorsi di chi compila.
const via = [[homedir(), '/casa'], [resolve(A, '..'), '/posta']].map(([a, b]) => `--remap-path-prefix=${a}=${b}`).join('\x1f')
execFileSync('npx', ['--yes', '@tauri-apps/cli@2.13.1', 'build', '--ci', '--bundles', 'appimage', '--config', JSON.stringify({ version: v, bundle: { active: true, category: 'Productivity' } })], { cwd: A, stdio: 'inherit', env: { ...process.env, ...canale(), CARGO_ENCODED_RUSTFLAGS: via, APPIMAGE_EXTRACT_AND_RUN: '1' } })
const f = readdirSync(O).filter(n => n.endsWith('.AppImage') && n.includes(`_${v}_`)); if (f.length !== 1) throw new Error('AppImage non trovata in ' + O)
mkdirSync(U, { recursive: true }); const fine = join(U, `Posta-${v}-x86_64.AppImage`); copyFileSync(join(O, f[0]), fine); chmodSync(fine, 0o755); console.log(fine)
