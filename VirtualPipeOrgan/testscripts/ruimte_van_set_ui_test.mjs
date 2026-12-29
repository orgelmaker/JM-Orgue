// De keuzes voor schakelgeluiden en ruimtelijke galm: alleen zichtbaar als de set ze biedt, en zonder tweede galm ernaast.
// Gebruik: node testscripts/ruimte_van_set_ui_test.mjs --playwright <pad naar index.mjs> (of PLAYWRIGHT_MODULE)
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
  const page = await browser.newPage({ viewport: { width: 1440, height: 1000 } });
  const errors = [];
  page.on('pageerror', e => { if (!/ResizeObserver/.test(e)) errors.push(String(e)); });
  page.setDefaultTimeout(5000);
  await page.route('**/ruimte-test', r => r.fulfill({ contentType: 'text/html', body: '<!doctype html><main style="height:100vh;overflow:auto"></main>' }));
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/ruimte-test`);
  await page.evaluate(async () => {
    const [{ monteer }, { mockIPC, mockWindows }, { default: Console }] = await Promise.all([import('/monteer.js'),
      import('/node_modules/@tauri-apps/api/mocks.js'), import('/src/components/Console.svelte'), import('/src/styles.css')]);
    const vlaggen = { ruimte_van_set: false, schakelgeluiden_van_set: true };
    const s = window.fixture = { vlaggen, gezet: [] };
    mockWindows('main');
    mockIPC(async (command, args) => {
      if (command === 'get_orgel_vlaggen') return { ...vlaggen };
      if (command === 'set_orgel_vlag') { s.gezet.push([args.naam, args.aan]); vlaggen[args.naam] = args.aan; return { ...vlaggen }; }
      if (/^(get_|list_).*(s|bindings|mappings|devices)$/.test(command)) return [];
      throw Error('Niet in deze proef: ' + command);
    }, { shouldMockEvents: true });
    s.toon = akoestiek => {
      s.c?.$destroy();
      const acoustics = { valid: true, enclosures: [], ranks: 2, bound_pipes: 2, mix_groups: 3, outputs: 1, effect_registers: 0, warnings: [],
        impulse_responses: [], linked_switches: 0, spatial_available: false, spatial_active: false, spatial_error: null, ...akoestiek };
      s.c = monteer(Console, { target: document.querySelector('main'), props: { activeView: 'orgel', showOrganBrowser: false, simpleMode: false,
        organInfo: { id: 'proef' + Math.random(), name: 'Proef', has_real_samples: true,
          divisions: [{ name: 'Manuaal', display_name: 'Manuaal', stops: [] }], couplers: [], background_sounds: [], acoustics } } });
    };
  });
  const toon = async akoestiek => {
    await page.evaluate(a => window.fixture.toon(a), akoestiek);
    await page.evaluate(() => window.fixture.c.$set({ activeView: 'orgel-instellingen' }));
    await page.locator('.instellingen-nav-knop').last().click();
    await page.waitForTimeout(150);
  };
  const ruimte = page.getByTestId('ruimte-van-set'), schakel = page.getByTestId('schakelgeluiden-van-set'), actief = page.getByTestId('ruimte-actief');
  const soorten = page.locator('.reverb-type-selector');

  await toon({});
  assert.deepEqual([await ruimte.count(), await schakel.count(), await actief.count(), await soorten.count()], [0, 0, 0, 1], 'set zonder de velden: niets extra');

  await toon({ linked_switches: 7, spatial_available: true });
  assert.deepEqual([await ruimte.isChecked(), await schakel.isChecked(), await soorten.count()], [false, true, 1]);
  await ruimte.click();
  await schakel.click();
  assert.deepEqual(await page.evaluate(() => window.fixture.gezet), [['ruimte_van_set', true], ['schakelgeluiden_van_set', false]]);

  await toon({ spatial_available: true, spatial_active: true });
  assert.deepEqual([await actief.count(), await soorten.count(), await page.locator('.reverb-ir-control').count()], [1, 0, 0], 'actief: geen tweede galm te kiezen');

  await toon({ spatial_available: true, spatial_error: 'proefreden' });
  assert.equal(await page.getByText('proefreden').count(), 1, 'de reden staat in beeld');
  assert.equal(await soorten.count(), 1, 'de gewone galm blijft te kiezen');
  assert.deepEqual(errors, []);
  console.log('OK: keuzes voor schakelgeluiden en ruimtelijke galm');
} finally {
  await browser?.close();
  await server.close();
}
