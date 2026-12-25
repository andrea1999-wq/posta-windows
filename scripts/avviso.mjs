// L'avviso firmato che le app leggono per aggiornarsi. Uso: node scripts/avviso.mjs windows|android FILE   -> ultima.txt accanto al file
// La chiave privata (PEM, curva P-256) arriva da POSTA_CHIAVE_AGGIORNAMENTI. Si crea con:
//   openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out aggiornamenti.key
//   openssl pkey -in aggiornamenti.key -pubout -outform DER | base64 -w0     # quella pubblica, per POSTA_AGG_CHIAVE
import { createHash, createPrivateKey, createPublicKey, sign } from 'node:crypto'
import { readFileSync, writeFileSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'
import { canale, versione } from './canale.mjs'
const [quale, file] = process.argv.slice(2), v = versione()
if (!['windows', 'android'].includes(quale) || !file) throw new Error('Uso: node scripts/avviso.mjs windows|android FILE')
if (!basename(file).includes(`-${v}`)) throw new Error(`${file} non è la versione ${v}`)
const chiave = createPrivateKey(process.env.POSTA_CHIAVE_AGGIORNAMENTI ?? '')
// Con un'altra chiave le app installate rifiuterebbero tutto, senza dirlo a chi pubblica.
if (createPublicKey(chiave).export({ type: 'spki', format: 'der' }).toString('base64') !== canale().POSTA_AGG_SPKI) throw new Error('La chiave privata non corrisponde a POSTA_AGG_CHIAVE')
const b = readFileSync(file), testo = Buffer.from(JSON.stringify({ versione: v, data: new Date().toISOString(), [quale]: { file: basename(file), sha256: createHash('sha256').update(b).digest('hex'), misura: b.length } }))
writeFileSync(join(dirname(file), 'ultima.txt'), Buffer.concat([Buffer.from(sign('sha256', testo, chiave).toString('base64') + '\n'), testo]))
console.log(testo.toString())
