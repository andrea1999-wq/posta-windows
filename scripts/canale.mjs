// Dove le app cercano gli aggiornamenti: le release del repo che le compila. Lo dicono due variabili, che non sono segrete:
//   POSTA_AGG_BASE=https://github.com/UTENTE/REPO/releases   POSTA_AGG_CHIAVE=chiave pubblica (SPKI in base64, vedi avviso.mjs)
// Senza, le app si compilano lo stesso ma non cercano aggiornamenti.
import { createPublicKey } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
const R = resolve(import.meta.dirname, '..')
/** Compilatori e strumenti stanno accanto al repo, mai dentro. */
export const STRUMENTI = process.env.POSTA_STRUMENTI ?? resolve(R, '../posta-strumenti')
/** Nel file pubblicato non devono restare i percorsi di chi compila. */
export const anonimi = () => [[process.env.CARGO_HOME ?? join(homedir(), '.cargo'), '/cargo'], [R, '/posta'], [homedir(), '/casa']].map(([a, b]) => `--remap-path-prefix=${a}=${b}`).join('\x1f')
/** Ogni parte ha la sua: nel codice comune stanno insieme in versions.json, nei repo pubblici ognuno ha la propria in package.json. */
export const versioni = () => JSON.parse(readFileSync(join(R, 'versions.json'), 'utf8'))
export const versione = parte => existsSync(join(R, 'versions.json')) ? versioni()[parte] : JSON.parse(readFileSync(join(R, 'package.json'), 'utf8')).version
/** Android ne ha due (1.32), le altre tre (1.25.0). */
export const FORMA = { webui: /^\d{1,2}\.\d{1,2}\.\d{1,2}$/, windows: /^\d{1,2}\.\d{1,2}\.\d{1,2}$/, android: /^\d{1,2}\.\d{1,2}$/ }
export function canale() {
  const { POSTA_AGG_BASE: base, POSTA_AGG_CHIAVE: chiave } = process.env
  if (!base || !chiave) return {}
  if (!/^https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/releases$/.test(base)) throw new Error('POSTA_AGG_BASE non è un indirizzo di release')
  const spki = createPublicKey({ key: Buffer.from(chiave, 'base64'), format: 'der', type: 'spki' }).export({ type: 'spki', format: 'der' })
  // Il punto della curva da solo (65 byte in fondo) per l'app PC, la chiave intera per Android.
  return { POSTA_AGG_BASE: base, POSTA_AGG_REPO: base.slice(19, -9), POSTA_AGG_FIRMA: spki.subarray(-65).toString('base64'), POSTA_AGG_SPKI: spki.toString('base64') }
}
