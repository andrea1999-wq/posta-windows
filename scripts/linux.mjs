// App per Linux a 64 bit: AppImage con dentro ciò che serve, e pacchetti deb, rpm e Arch con le librerie del sistema.
// Uso: node scripts/linux.mjs   -> uscita/Posta-…    Va compilata sul sistema più vecchio che deve farla girare: su GitHub è Ubuntu 22.04.
import { execFileSync } from 'node:child_process'
import { join, resolve } from 'node:path'
import { anonimi, canale } from './canale.mjs'
const A = resolve(import.meta.dirname, '../app'), programma = resolve(process.env.CARGO_TARGET_DIR ?? join(A, 'target'), 'release/Posta')
const run = (c, a, env = {}) => execFileSync(c, a, { cwd: A, stdio: 'inherit', env: { ...process.env, ...env } })
run('cargo', ['build', '--release', '--locked'], { ...canale(), CARGO_ENCODED_RUSTFLAGS: anonimi() })
run('bash', ['packaging/linux.sh', programma])
run('bash', ['packaging/packages.sh', programma])
