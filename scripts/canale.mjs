// Where the apps look for updates: the releases of the repository that builds them. Two variables say so, and they
// aren't secret:
//   POSTA_UPDATE_BASE=https://github.com/USER/REPO/releases   POSTA_UPDATE_KEY=public key (SPKI in base64, see avviso.mjs)
// Without them the apps are built all the same but don't look for updates.
import { createPublicKey } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
const R = resolve(import.meta.dirname, '..');
/** Compilers and tools are next to the repository, never inside it. */
export const TOOLS = process.env.POSTA_TOOLS ?? resolve(R, '../posta-strumenti');
/** The paths of whoever builds must not stay in the published file. */
export const anonymous = () =>
  [
    [process.env.CARGO_HOME ?? join(homedir(), '.cargo'), '/cargo'],
    [R, '/posta'],
    [homedir(), '/casa'],
  ]
    .map(([a, b]) => `--remap-path-prefix=${a}=${b}`)
    .join('\x1f');
/**
 * Each part has its own: in the shared code they are together in versions.json, in the public repositories each one has
 * its own in package.json.
 */
export const versions = () => JSON.parse(readFileSync(join(R, 'versions.json'), 'utf8'));
export const versionOf = (part) =>
  existsSync(join(R, 'versions.json'))
    ? versions()[part]
    : JSON.parse(readFileSync(join(R, 'package.json'), 'utf8')).version;
/** Android has two of them (1.32), the others three (1.25.0). */
export const SHAPE = {
  webui: /^\d{1,2}\.\d{1,2}\.\d{1,2}$/,
  windows: /^\d{1,2}\.\d{1,2}\.\d{1,2}$/,
  android: /^\d{1,2}\.\d{1,2}$/,
};
export function channel() {
  const { POSTA_UPDATE_BASE: base, POSTA_UPDATE_KEY: key } = process.env;
  if (!base || !key) return {};
  if (!/^https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/releases$/.test(base))
    throw new Error('POSTA_UPDATE_BASE non è un indirizzo di release');
  const spki = createPublicKey({ key: Buffer.from(key, 'base64'), format: 'der', type: 'spki' }).export({
    type: 'spki',
    format: 'der',
  });
  // Only the point of the curve (the last 65 bytes) for the PC app, the whole key for Android.
  return {
    POSTA_UPDATE_BASE: base,
    POSTA_UPDATE_REPO: base.slice(19, -9),
    POSTA_UPDATE_SIGNATURE: spki.subarray(-65).toString('base64'),
    POSTA_UPDATE_SPKI: spki.toString('base64'),
  };
}
