// App for 64-bit Linux: an AppImage with everything it needs inside, and deb, rpm and Arch packages with the system's
// libraries.
// Usage: node scripts/linux.mjs   -> uscita/Posta-…    It must be built on the oldest system that has to run it: on
// GitHub that is Ubuntu 22.04.
import { execFileSync } from 'node:child_process';
import { join, resolve } from 'node:path';
import { anonymous, channel } from './canale.mjs';
const A = resolve(import.meta.dirname, '../app'),
  program = resolve(process.env.CARGO_TARGET_DIR ?? join(A, 'target'), 'release/Posta');
const run = (c, a, env = {}) => execFileSync(c, a, { cwd: A, stdio: 'inherit', env: { ...process.env, ...env } });
run('cargo', ['build', '--release', '--locked'], { ...channel(), CARGO_ENCODED_RUSTFLAGS: anonymous() });
run('bash', ['packaging/linux.sh', program]);
run('bash', ['packaging/packages.sh', program]);
