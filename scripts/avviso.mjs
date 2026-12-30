// L'avviso firmato che le app leggono per aggiornarsi. Uso: node scripts/avviso.mjs windows FILE [linux FILE] [deb FILE] [rpm FILE] [arch FILE] | android FILE   -> ultima.txt accanto al primo file
// La chiave privata (PEM, curva P-256) arriva da POSTA_CHIAVE_AGGIORNAMENTI. Si crea con:
//   openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out aggiornamenti.key
//   openssl pkey -in aggiornamenti.key -pubout -outform DER | base64 -w0     # quella pubblica, per POSTA_AGG_CHIAVE
import { createHash, createPrivateKey, createPublicKey, sign } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { canale, versione } from './canale.mjs'
const a = process.argv.slice(2), v = versione(a[0] === 'android' ? 'android' : 'windows'), pezzi = {}, file = a[1]
for (let i = 0; i < Math.max(a.length, 1); i += 2) {
  const [quale, f] = [a[i], a[i + 1]]
  if (!['windows', 'linux', 'deb', 'rpm', 'arch', 'android'].includes(quale) || !f) throw new Error('Uso: node scripts/avviso.mjs windows FILE [linux FILE] [deb FILE] [rpm FILE] [arch FILE] | android FILE')
  if (!basename(f).includes(`-${v}`)) throw new Error(`${f} non è la versione ${v}`)
  const b = readFileSync(f); pezzi[quale] = { file: basename(f), sha256: createHash('sha256').update(b).digest('hex'), misura: b.length }
}
const chiave = createPrivateKey(process.env.POSTA_CHIAVE_AGGIORNAMENTI ?? '')
// Con un'altra chiave le app installate rifiuterebbero tutto, senza dirlo a chi pubblica.
if (createPublicKey(chiave).export({ type: 'spki', format: 'der' }).toString('base64') !== canale().POSTA_AGG_SPKI) throw new Error('La chiave privata non corrisponde a POSTA_AGG_CHIAVE')
const testo = Buffer.from(JSON.stringify({ versione: v, data: new Date().toISOString(), ...pezzi }))
writeFileSync(join(dirname(file), 'ultima.txt'), Buffer.concat([Buffer.from(sign('sha256', testo, chiave).toString('base64') + '\n'), testo]))
console.log(testo.toString())
