// Gekleurde stemmen staan alleen op het scherm in kleur: het notatievenster drukt noten en stokken zwart af.
// Gebruik: node testscripts/notatie_afdruk_ui_test.mjs --playwright <pad naar index.mjs> (of PLAYWRIGHT_MODULE)
import { monteerPlugin } from './svelte_monteer.mjs';
import assert from 'node:assert/strict';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const ui = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../ui');
const { values } = parseArgs({ options: {
  playwright: { type: 'string', default: process.env.PLAYWRIGHT_MODULE },
  chrome: { type: 'string', default: 'C:/Program Files/Google/Chrome/Application/chrome.exe' },
  beeld: { type: 'string' },
} });
const { chromium } = await import(values.playwright ? pathToFileURL(path.resolve(values.playwright)).href : 'playwright');
const { createServer } = await import(pathToFileURL(path.join(ui, 'node_modules/vite/dist/node/index.js')).href);
// Dezelfde bladmuziekbibliotheek als het venster, los te laden in de testpagina.
const osmdPlugin = { name: 'jm-osmd', resolveId: id => (id === '/osmd-voor-test.js' ? id : null),
  load: id => (id === '/osmd-voor-test.js' ? "export { OpenSheetMusicDisplay } from 'opensheetmusicdisplay';" : null) };
const server = await createServer({ root: ui, configFile: path.join(ui, 'vite.config.js'), plugins: [monteerPlugin, osmdPlugin],
  logLevel: 'error', server: { host: '127.0.0.1', port: 0, strictPort: false, hmr: false } });
let browser;
try {
  await server.listen();
  browser = await chromium.launch({ executablePath: values.chrome, headless: true });
  const page = await browser.newPage({ viewport: { width: 1200, height: 800 } });
  await page.route('**/afdruk-test', r => r.fulfill({ contentType: 'text/html', body: '<!doctype html><main style="height:100vh"></main>' }));
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/afdruk-test`);
  await page.evaluate(async () => {
    const [{ monteer }, { mockIPC, mockWindows }, { default: Venster }, { OpenSheetMusicDisplay }] = await Promise.all([
      import('/monteer.js'), import('/node_modules/@tauri-apps/api/mocks.js'),
      import('/src/components/NotationWindow.svelte'), import('/osmd-voor-test.js'), import('/src/styles.css')]);
    mockWindows('notation');
    mockIPC(async command => { if (/^(get_|list_).*s$/.test(command)) return []; throw Error('Niet in deze proef: ' + command); }, { shouldMockEvents: true });
    monteer(Venster, { target: document.querySelector('main') });
    const noot = (stap, stem, kleur) => `<note><pitch><step>${stap}</step><octave>${stem === 1 ? 5 : 4}</octave></pitch><duration>1</duration><voice>${stem}</voice><type>quarter</type><stem>${stem === 1 ? 'up' : 'down'}</stem><notehead color="${kleur}">normal</notehead></note>`;
    const xml = `<?xml version="1.0"?><score-partwise version="3.1"><part-list><score-part id="P1"><part-name>Proef</part-name></score-part></part-list><part id="P1"><measure number="1"><attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>${'CDEF'.split('').map(s => noot(s, 1, '#C02020')).join('')}<backup><duration>4</duration></backup>${'CDEF'.split('').map(s => noot(s, 2, '#2040C0')).join('')}</measure></part></score-partwise>`;
    const host = document.querySelector('.osmd-host');
    host.classList.remove('verborgen'); host.replaceChildren();
    const osmd = new OpenSheetMusicDisplay(host, { backend: 'svg', autoResize: false, coloringEnabled: true, colorStemsLikeNoteheads: true });
    await osmd.load(xml); osmd.render();
  });
  // Per deel van de bladmuziek: de kleur in het bestand en de kleur die de browser gebruikt.
  const kleuren = soort => page.evaluate(soort => {
    const uit = {};
    for (const e of document.querySelectorAll(`.osmd-host svg [${soort}]`)) {
      const k = `${e.getAttribute(soort)} -> ${getComputedStyle(e)[soort]}`; uit[k] = (uit[k] || 0) + 1;
    }
    return uit;
  }, soort);
  const scherm = { fill: await kleuren('fill'), stroke: await kleuren('stroke') };
  await page.emulateMedia({ media: 'print' });
  const papier = { fill: await kleuren('fill'), stroke: await kleuren('stroke') };
  if (values.beeld) { console.log(scherm, papier); await page.pdf({ path: values.beeld }); }
  assert(Object.keys(scherm.fill).some(k => /rgb\(192, 32, 32\)/.test(k)), 'op het scherm hoort stem 1 rood te zijn');
  assert(Object.keys(scherm.fill).some(k => /rgb\(32, 64, 192\)/.test(k)), 'op het scherm hoort stem 2 blauw te zijn');
  for (const soort of ['fill', 'stroke']) for (const k of Object.keys(papier[soort])) {
    assert(/-> (rgb\(0, 0, 0\)|none)$/.test(k), `op papier niet zwart (${soort}): ${k}`);
  }
  console.log('Notatie afdrukken: gekleurde stemmen op het scherm, zwart op papier');
} finally { await browser?.close(); await server.close(); }
