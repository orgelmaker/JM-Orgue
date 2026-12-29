// `tauri build` weigert te bouwen als een Tauri-pakket in npm en in Rust een andere hoofd- of
// tussenversie heeft. De gewone tests merken dat niet; deze controle wel, bij elke push.
// Gebruik: node testscripts/check_tauri_versies.mjs [Cargo.lock] [package-lock.json]
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const wortel = fileURLToPath(new URL('..', import.meta.url));
const cargoPad = process.argv[2] ?? `${wortel}/Cargo.lock`;
const npmPad = process.argv[3] ?? `${wortel}/ui/package-lock.json`;

const rust = new Map();
for (const m of readFileSync(cargoPad, 'utf8').matchAll(/name = "([^"]+)"\r?\nversion = "([^"]+)"/g)) rust.set(m[1], m[2]);
const kort = (v) => v.split('.').slice(0, 2).join('.');

let gecontroleerd = 0;
const fouten = [];
for (const [pad, info] of Object.entries(JSON.parse(readFileSync(npmPad, 'utf8')).packages ?? {})) {
  const naam = pad.match(/^node_modules\/@tauri-apps\/(api|plugin-[\w-]+)$/)?.[1];
  if (!naam) continue;
  const crate = naam === 'api' ? 'tauri' : `tauri-${naam}`;
  const versie = rust.get(crate);
  gecontroleerd += 1;
  if (!versie) fouten.push(`@tauri-apps/${naam} ${info.version}: ${crate} ontbreekt in Cargo.lock`);
  else if (kort(versie) !== kort(info.version)) fouten.push(`@tauri-apps/${naam} ${info.version} past niet bij ${crate} ${versie}`);
}
if (gecontroleerd === 0) fouten.push('geen enkel Tauri-pakket gevonden; klopt het pad?');
if (fouten.length) {
  console.error(`Tauri-versies lopen uiteen:\n  ${fouten.join('\n  ')}\nWerk npm en Rust samen bij.`);
  process.exit(1);
}
console.log(`Tauri-versies gelijk (${gecontroleerd} pakketten).`);
