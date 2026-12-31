// The signed announcement the apps read to update themselves. Usage: node scripts/avviso.mjs windows FILE [linux FILE]
// [deb FILE] [rpm FILE] [arch FILE] | android FILE   -> ultima.txt next to the first file
// The private key (PEM, curve P-256) comes from POSTA_CHIAVE_AGGIORNAMENTI. It is created with:
//   openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out aggiornamenti.key
//   openssl pkey -in aggiornamenti.key -pubout -outform DER | base64 -w0     # the public one, for POSTA_AGG_CHIAVE
import { createHash, createPrivateKey, createPublicKey, sign } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';
import { channel, versionOf } from './canale.mjs';
const a = process.argv.slice(2),
  v = versionOf(a[0] === 'android' ? 'android' : 'windows'),
  pieces = {},
  file = a[1];
for (let i = 0; i < Math.max(a.length, 1); i += 2) {
  const [which, f] = [a[i], a[i + 1]];
  if (!['windows', 'linux', 'deb', 'rpm', 'arch', 'android'].includes(which) || !f)
    throw new Error(
      'Uso: node scripts/avviso.mjs windows FILE [linux FILE] [deb FILE] [rpm FILE] [arch FILE] | android FILE',
    );
  if (!basename(f).includes(`-${v}`)) throw new Error(`${f} non è la versione ${v}`);
  const b = readFileSync(f);
  pieces[which] = { file: basename(f), sha256: createHash('sha256').update(b).digest('hex'), misura: b.length };
}
const key = createPrivateKey(process.env.POSTA_CHIAVE_AGGIORNAMENTI ?? '');
// With another key the installed apps would refuse everything, without telling whoever publishes.
if (createPublicKey(key).export({ type: 'spki', format: 'der' }).toString('base64') !== channel().POSTA_AGG_SPKI)
  throw new Error('La chiave privata non corrisponde a POSTA_AGG_CHIAVE');
const text = Buffer.from(JSON.stringify({ versione: v, data: new Date().toISOString(), ...pieces }));
writeFileSync(
  join(dirname(file), 'ultima.txt'),
  Buffer.concat([Buffer.from(sign('sha256', text, key).toString('base64') + '\n'), text]),
);
console.log(text.toString());
