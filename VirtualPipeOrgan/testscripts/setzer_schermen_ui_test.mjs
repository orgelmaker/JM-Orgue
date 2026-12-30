// De setzerstand is op alle schermen gelijk, en inleren laat zien wat er gebeurt.
// Twee echte pagina's (hoofdvenster en extra scherm) delen de opslag; de backend is hier nagebootst.
// Gebruik: node testscripts/setzer_schermen_ui_test.mjs --playwright <pad naar index.mjs> (of PLAYWRIGHT_MODULE)
import { monteerPlugin } from './svelte_monteer.mjs';
import assert from 'node:assert/strict';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const ui = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../ui');
const { values } = parseArgs({ options: {
  playwright: { type: 'string', default: process.env.PLAYWRIGHT_MODULE },
  chrome: { type: 'string', default: 'C:/Program Files/Google/Chrome/Application/chrome.exe' },
} });
const { chromium } = await import(values.playwright ? pathToFileURL(path.resolve(values.playwright)).href : 'playwright');
const { createServer } = await import(pathToFileURL(path.join(ui, 'node_modules/vite/dist/node/index.js')).href);
const server = await createServer({ root: ui, configFile: path.join(ui, 'vite.config.js'), plugins: [monteerPlugin],
  logLevel: 'error', server: { host: '127.0.0.1', port: 0, strictPort: false, hmr: false } });
let browser;
try {
  await server.listen();
  browser = await chromium.launch({ executablePath: values.chrome, headless: true });
  const context = await browser.newContext();
  const paginas = [], errors = [], meldingen = [], koppelingen = [];
  let stand = { organ: '', level: 1, preset: -1, set_mode: false, data: [] };
  let leer = null; // lopende inleer: functie die hem afrondt
  const zend = (event, payload) => Promise.all(paginas.map(p => p.evaluate(([e, d]) => window.zend(e, d), [event, payload])));
  await context.exposeFunction('backend', async (command, args) => {
    if (command === 'get_setzer_state') return stand;
    if (command === 'report_setzer_state') {
      meldingen.push(args);
      if (args.alleenData) { stand.data = args.data; return null; }
      stand = { organ: args.organ, level: args.level, preset: args.preset, set_mode: args.setMode, data: args.data };
      zend('jm-orgue:setzer-stand', { stand, bron: args.bron });
      return null;
    }
    if (command === 'learn_preset_binding') {
      const r = await new Promise(ok => { leer = ok; });
      leer = null;
      if (r) koppelingen.push({ preset_num: args.presetNum, trigger_type: 'note', note: 1 });
      return r;
    }
    if (command === 'cancel_keyboard_note_learn') { leer?.(null); return null; }
    if (/^get_preset_bindings/.test(command)) return koppelingen;
    if (command === 'get_crescendo_state') return [false, 0, 0];
    if (/^(get_|list_).*(s|bindings|mappings|devices)$/.test(command)) return [];
    if (/^(poll_preset_trigger|set_drawn_stops|set_active_couplers)$/.test(command)) return null;
    throw Error('Niet in deze proef: ' + command);
  });
  const open = async (breedte, onderdeel, props) => {
    const page = await context.newPage();
    await page.setViewportSize({ width: breedte, height: 700 });
    page.setDefaultTimeout(4000);
    page.on('pageerror', e => { if (!/ResizeObserver/.test(e)) errors.push(String(e)); });
    await page.route('**/setzer-test', r => r.fulfill({ contentType: 'text/html', body: '<!doctype html><main style="height:100vh"></main>' }));
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/setzer-test`);
    await page.evaluate(async ([naam, p]) => {
      const [{ monteer }, { mockIPC, mockWindows }, { default: Onderdeel }, { emit }] = await Promise.all([import('/monteer.js'),
        import('/node_modules/@tauri-apps/api/mocks.js'), import(`/src/components/${naam}.svelte`),
        import('/node_modules/@tauri-apps/api/event.js'), import('/src/styles.css')]);
      mockWindows('main');
      mockIPC((command, args) => window.backend(command, args ?? {}), { shouldMockEvents: true });
      window.zend = (e, d) => emit(e, d);
      window.organ = { id: 'setzer-orgel', name: 'Proef', couplers: [], divisions: [{ name: 'Manuaal', display_name: 'Manuaal',
        stops: [{ id: 'r1', name: 'Register', pitch: "8'", drawn: true, midi_action_code: 1000, internal_stop_id: 1 }] }] };
      window.maak = () => { window.c = monteer(Onderdeel, { target: document.querySelector('main'), props: { organInfo: window.organ, ...p } }); };
      window.maak();
    }, [onderdeel, props]);
    paginas.push(page);
    return page;
  };
  const wacht = async (page, tekst, uitleg) => {
    await page.waitForFunction(t => document.querySelector('.setzer-display')?.textContent.trim() === t, tekst)
      .catch(async () => assert.equal((await page.textContent('.setzer-display')).trim(), tekst, uitleg));
  };
  const klik = (page, tekst) => page.locator('.setzer-btn').filter({ hasText: new RegExp('^' + tekst.replace('+', '\\+') + '$') }).first().click();

  const hoofd = await open(1400, 'SetzerBar', { consumeMidiTriggers: true });
  const extra = await open(520, 'SetzerBar', { consumeMidiTriggers: false });
  await klik(hoofd, '3');
  await wacht(hoofd, '003', 'hoofdvenster');
  await wacht(extra, '003', 'extra scherm volgt het hoofdvenster');
  await klik(extra, '+10');
  await klik(extra, '+1');
  await wacht(extra, '014', 'extra scherm zelf');
  await wacht(hoofd, '014', 'hoofdvenster volgt het extra scherm');
  // SET op het ene scherm, opslaan op het andere; het stipje komt op beide.
  await klik(hoofd, 'SET');
  await extra.locator('.set-btn.active').waitFor();
  await klik(extra, '5');
  await wacht(hoofd, '015', 'opgeslagen nummer');
  await hoofd.locator('.digit-btn.has-data').filter({ hasText: '5' }).waitFor();
  assert.equal(await hoofd.locator('.set-btn.active').count(), 0, 'SET is overal weer uit');
  // Geheugenniveau en G.C.
  await hoofd.locator('.memory-btn').nth(3).click();
  await extra.locator('.memory-btn.active').filter({ hasText: '4' }).waitFor();
  assert.equal(await extra.locator('.digit-btn.has-data').count(), 0, 'ander niveau is leeg');
  await hoofd.locator('.memory-btn').nth(0).click();
  await extra.locator('.digit-btn.has-data').waitFor();
  // Het nummer blijft in beeld op een smal scherm.
  const vak = await extra.locator('.setzer-display').boundingBox();
  assert(vak.x >= 0 && vak.x + vak.width <= 520, 'nummer buiten beeld op een smal scherm: ' + JSON.stringify(vak));
  const boven = await extra.evaluate(([x, y]) => document.elementFromPoint(x, y)?.className, [vak.x + vak.width / 2, vak.y + vak.height / 2]);
  assert.match(String(boven), /setzer-display/, 'nummer wordt afgedekt');
  // Balk weg (ander tabblad) en terug: de stand blijft, ook als een ander scherm intussen verder ging.
  await hoofd.evaluate(() => window.c.$destroy());
  await klik(extra, '+1');
  await hoofd.evaluate(() => window.maak());
  await wacht(hoofd, '016', 'stand na terugkeer');
  const aantal = meldingen.length;
  await hoofd.waitForTimeout(400);
  assert(meldingen.length <= aantal + 1, 'schermen blijven elkaar berichten sturen');
  await klik(hoofd, 'G.C.');
  await wacht(extra, '---', 'G.C.');
  console.log('OK stand gelijk op beide schermen');

  // Inleren op de balk: aanwijzing, gelukt, geen signaal, annuleren.
  const melding = hoofd.getByTestId('setzer-leer');
  const start = async () => {
    await hoofd.locator('.digit-btn').first().click({ button: 'right' });
    await hoofd.locator('.setzer-context-menu button').first().click();
    await melding.locator('button').waitFor();
    while (!leer) await hoofd.waitForTimeout(20);
  };
  await start(); leer('Learned');
  await hoofd.locator('.digit-btn.has-midi').waitFor();
  assert.equal(await melding.locator('button').count(), 0);
  await start(); leer(null);
  await hoofd.locator('.setzer-leer.fout').waitFor();
  await start(); await melding.locator('button').click();
  await melding.waitFor({ state: 'detached' });
  await hoofd.waitForTimeout(100);
  assert.equal(await melding.count(), 0, 'na annuleren geen foutmelding');
  console.log('OK inleren op de balk');

  // De lijst op het tabblad Pistons.
  await hoofd.evaluate(() => localStorage.setItem('jm-orgue-inst-tab-alg', 'pistons'));
  const lijst = await open(1200, 'Console', { activeView: 'algemene-instellingen', showOrganBrowser: false, simpleMode: false });
  await lijst.locator('[aria-labelledby], .settings-block').filter({ has: lijst.locator('#sec-pistons-learn_title') }).locator('button').first().click();
  const rij = code => lijst.locator(`.fb-learn-row[data-actie="${code}"]`);
  for (let code = 0; code < 24; code++) await rij(code).waitFor();
  await rij(7).locator('button').first().click();
  while (!leer) await lijst.waitForTimeout(20);
  assert(await rij(8).locator('button').first().isDisabled(), 'één inleer tegelijk');
  leer('Learned');
  await lijst.waitForFunction(() => document.querySelector('.fb-learn-row[data-actie="7"] .fb-learn-note').textContent.includes('✓'));
  await rij(8).locator('button').first().click();
  while (!leer) await lijst.waitForTimeout(20);
  leer(null);
  await rij(8).locator('.mislukt').waitFor();
  await zend('jm-orgue:midi-actie', 7);
  await lijst.locator('.fb-learn-row.ingedrukt[data-actie="7"]').waitFor();
  await lijst.locator('.fb-learn-row.ingedrukt').waitFor({ state: 'detached' });
  console.log('OK lijst op het tabblad Pistons');
  assert.deepEqual(errors, []);
} finally {
  await browser?.close();
  await server.close();
}
