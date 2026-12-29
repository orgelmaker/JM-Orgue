// Koppelknoppen gedragen zich als registerknoppen: vegen zet ze aan of uit, Shift+slepen verplaatst ze.
// De tremulantknop en de effectknoppen vegen mee. Op een eigen bord uit de Consolebouwer werkt vegen net zo.
// Gebruik: node testscripts/koppels_vegen_ui_test.mjs --playwright <pad naar index.mjs> (of PLAYWRIGHT_MODULE)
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
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, hasTouch: true });
  const errors = [];
  page.on('pageerror', e => { if (!/ResizeObserver/.test(e)) errors.push(String(e)); });
  page.setDefaultTimeout(4000);
  await page.route('**/koppel-test', r => r.fulfill({ contentType: 'text/html', body: '<!doctype html><main style="height:100vh"></main>' }));
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/koppel-test`);
  await page.evaluate(async () => {
    const [{ monteer }, { mockIPC, mockWindows }, { default: Console }] = await Promise.all([import('/monteer.js'),
      import('/node_modules/@tauri-apps/api/mocks.js'), import('/src/components/Console.svelte'), import('/src/styles.css')]);
    const stop = id => ({ id, name: 'Register ' + id, pitch: "8'", drawn: false, midi_action_code: 1000 + +id.slice(1),
      internal_stop_id: +id.slice(1), groep: 'grond', familie: 'principaal',
      has_tremulant: true });
    const koppel = (id, name, type, i) => ({ id, name, coupler_type: type, active: false, source_division: 'Manuaal',
      target_division: 'Pedaal', display_in_division: 'Manuaal', midi_action_code: 500 + i });
    const s = window.fixture = { gewisseld: [], opdrachten: [], klikken: [], organ: { id: 'koppel-orgel', name: 'Proef', has_real_samples: true,
      divisions: [{ name: 'Manuaal', display_name: 'Manuaal', stops: ['r1', 'r2', 'r3'].map(stop) }],
      background_sounds: [{ name: 'Vogel', kind: 'toy' }, { name: 'Klokje', kind: 'toy' }],
      couplers: [koppel('k1', 'Koppel een', 'unison', 1), koppel('k2', 'Koppel twee', 'super', 2), koppel('k3', 'Koppel drie', 'sub', 3)] } };
    mockWindows('main');
    mockIPC(async (command, args) => {
      if (command === 'set_toy_active') { s.opdrachten.push(['effect', args.name, args.active]); return; }
      if (command === 'get_console_layout') return structuredClone(s.bord ?? null);
      if (command === 'play_stop_click_now') { s.klikken.push(args.internalStopId); return; }
      if (command === 'get_organ_info') return structuredClone(s.organ);
      if (/^(get_|list_).*(s|bindings|mappings|devices)$/.test(command)) return [];
      throw Error('Niet in deze proef: ' + command);
    }, { shouldMockEvents: true });
    s.maak = () => {
      s.c?.$destroy(); s.gewisseld = [];
      for (const x of s.organ.couplers) x.active = false;
      for (const x of s.organ.divisions[0].stops) x.drawn = false;
      const c = s.c = monteer(Console, { target: document.querySelector('main'),
        props: { organInfo: structuredClone(s.organ), activeView: 'orgel', showOrganBrowser: false, simpleMode: false } });
      const wissel = (lijst, veld) => ({ detail }) => {
        s.gewisseld.push(detail); const x = lijst().find(k => k.id === detail); x[veld] = !x[veld];
        c.$set({ organInfo: structuredClone(s.organ) });
      };
      c.$on('setTremulant', ({ detail }) => s.opdrachten.push(['tremulant', detail.division, detail.active]));
      c.$on('toggleCoupler', wissel(() => s.organ.couplers, 'active'));
      c.$on('toggleStop', wissel(() => s.organ.divisions[0].stops, 'drawn'));
    };
  });
  const knop = naam => page.locator('.stops-grid button, .coupler-bar button').filter({ hasText: naam });
  const midden = async naam => {
    const b = await knop(naam).boundingBox();
    assert(b, naam + ' niet zichtbaar');
    return [b.x + b.width / 2, b.y + b.height / 2];
  };
  const sleep = async (van, naar) => {
    await page.mouse.move(...await midden(van));
    await page.mouse.down();
    for (const n of naar) await page.mouse.move(...await midden(n), { steps: 8 });
    await page.mouse.up();
    await page.waitForTimeout(60);
  };
  const gewisseld = () => page.evaluate(() => window.fixture.gewisseld.splice(0));
  const volgorde = () => page.locator('.coupler-knob, .coupler-bar-btn').evaluateAll(l => l.map(x => x.textContent.trim().split(' ').pop()));
  let effecten = 0;
  for (const plaatsing of ['bar', 'division']) {
    await page.evaluate(p => {
      localStorage.clear();
      // organUiKey plakt het orgel aan de sleutel; de losse sleutel is de terugval.
      localStorage.setItem('jm-orgue-coupler-placement', p);
      localStorage.setItem('jm-orgue-visible-couplers', '{"k1":true,"k2":true,"k3":true}');
      window.fixture.maak();
    }, plaatsing);
    await knop('Koppel een').waitFor();
    assert.equal(await page.locator('.coupler-bar').count(), plaatsing === 'bar' ? 1 : 0, 'plaatsing ' + plaatsing);
    await knop('Koppel twee').click();
    assert.deepEqual(await gewisseld(), ['k2'], 'gewone klik wisselt één keer');
    await sleep('Koppel een', ['Koppel twee', 'Koppel drie']);
    assert.deepEqual(await gewisseld(), ['k1', 'k3'], 'vegen zet aan wat nog uit stond');
    await sleep('Koppel drie', ['Koppel twee', 'Koppel een']);
    assert.deepEqual((await gewisseld()).sort(), ['k1', 'k2', 'k3'], 'vegen vanaf een ingeschakelde koppel zet uit');
    await page.keyboard.down('Shift');
    await sleep('Koppel een', ['Koppel drie']);
    await page.keyboard.up('Shift');
    assert.deepEqual(await gewisseld(), [], 'verplaatsen schakelt niets');
    assert.deepEqual(await volgorde(), ['twee', 'drie', 'een'], 'nieuwe volgorde');
    assert.deepEqual(await page.evaluate(() => JSON.parse(localStorage.getItem('jm-orgue-stop-order-koppel-orgel'))['koppels:Manuaal']), ['k2', 'k3', 'k1']);
    // Vinger: zijwaarts vegen over de koppels.
    const cdp = await page.context().newCDPSession(page);
    const [a, b] = [await midden('Koppel twee'), await midden('Koppel een')];
    const vinger = (type, i) => cdp.send('Input.dispatchTouchEvent', { type,
      touchPoints: type === 'touchEnd' ? [] : [{ x: a[0] + (b[0] - a[0]) * i / 12, y: a[1] + (b[1] - a[1]) * i / 12 }] });
    await vinger('touchStart', 0);
    for (let i = 1; i <= 12; i++) await vinger('touchMove', i);
    await vinger('touchEnd');
    await page.waitForTimeout(60);
    assert.deepEqual(await gewisseld(), ['k2', 'k3', 'k1'], 'vegen met de vinger');
    await sleep('Register r1', ['Register r3']);
    assert.deepEqual(await gewisseld(), ['r1', 'r2', 'r3'], 'registers werken als voorheen');
    // De tremulant veegt mee, in beide richtingen; een gewone klik schakelt één keer.
    const opdrachten = () => page.evaluate(() => window.fixture.opdrachten.splice(0));
    const trem = page.locator('.stop-knob.tremulant');
    await opdrachten();
    await trem.click();
    await trem.click();
    assert.deepEqual(await opdrachten(), [['tremulant', 'Manuaal', true], ['tremulant', 'Manuaal', false]], 'klik op de tremulant');
    await sleep('Register r3', ['Register r2']);
    await gewisseld();
    await sleep('Register r3', ['Tremulant']);
    assert((await gewisseld()).includes('r3'));
    assert.deepEqual(await opdrachten(), [['tremulant', 'Manuaal', true]], 'vegen vanaf een register zet de tremulant aan');
    assert.equal(await trem.getAttribute('aria-pressed'), 'true');
    await page.keyboard.down('Shift');
    await sleep('Tremulant', ['Register r1']);
    await page.keyboard.up('Shift');
    assert.deepEqual([await gewisseld(), await opdrachten()], [[], []], 'Shift+slepen van de tremulant doet niets');
    await sleep('Tremulant', ['Register r3']);
    assert.deepEqual(await opdrachten(), [['tremulant', 'Manuaal', false]], 'vegen vanaf de tremulant zet uit');
    assert((await gewisseld()).includes('r3'));
    if (await knop('Vogel').count()) {
      await sleep('Vogel', ['Klokje']);
      assert.deepEqual(await opdrachten(), [['effect', 'Vogel', true], ['effect', 'Klokje', true]], 'effectknoppen vegen');
      assert.deepEqual(await gewisseld(), [], 'effectknop is geen register');
      effecten += 1;
      await sleep('Klokje', ['Vogel']);
      await opdrachten();
    }
    console.log('OK', plaatsing);
  }
  assert(effecten > 0, 'effectknoppen niet in beeld');

  // Eigen bord: registers, tremulant en koppels, ook een koppel die in de koppelbalk verborgen is (k3).
  const bewaard = await page.evaluate(() => ({ ...localStorage }));
  for (const metTremulant of [true, false]) {
    await page.evaluate(async metTremulant => {
      const { defaultConsoleLayout, consoleLayoutError } = await import('/src/lib/consoleLayout.js');
      const s = window.fixture;
      s.bord = defaultConsoleLayout(s.organ, { name: 'Eigen bord' });
      if (!metTremulant) for (const p of s.bord.pages) p.elements = p.elements.filter(e => e.kind !== 'tremulant');
      if (consoleLayoutError(s.bord)) throw Error('proefbord ongeldig: ' + consoleLayoutError(s.bord));
      localStorage.clear();
      localStorage.setItem('jm-orgue-visible-couplers', '{"k1":true,"k2":true,"k3":false}');
      s.maak(); s.opdrachten.length = 0; s.klikken.length = 0;
    }, metTremulant);
    const bordKnop = naam => page.locator('.console-surface button').filter({ hasText: naam }).first();
    await bordKnop('Koppel een').waitFor();
    const plek = async naam => {
      await bordKnop(naam).scrollIntoViewIfNeeded();
      const b = await bordKnop(naam).boundingBox();
      return [b.x + b.width / 2, b.y + b.height / 2];
    };
    const veeg = async (...namen) => {
      await page.mouse.move(...await plek(namen[0]));
      await page.mouse.down();
      for (const n of namen.slice(1)) await page.mouse.move(...await plek(n), { steps: 12 });
      await page.mouse.up();
      await page.waitForTimeout(60);
    };
    const opdrachten = () => page.evaluate(() => window.fixture.opdrachten.splice(0));
    const klikken = () => page.evaluate(() => window.fixture.klikken.splice(0));
    await bordKnop('Register r2').click();
    assert.deepEqual([await gewisseld(), await klikken()], [['r2'], [2]], 'bord: een klik schakelt één keer, met registerklik');
    await veeg('Register r1', 'Register r3');
    assert.deepEqual(await gewisseld(), ['r1', 'r3'], 'bord: vegen zet aan wat nog uit stond');
    await veeg('Register r3', 'Register r1');
    assert.deepEqual((await gewisseld()).sort(), ['r1', 'r2', 'r3'], 'bord: terugvegen zet uit');
    await veeg('Koppel een', 'Koppel drie');
    assert.deepEqual(await gewisseld(), ['k1', 'k2', 'k3'], 'bord: koppels vegen, ook een in de koppelbalk verborgen koppel');
    await bordKnop('Tremulant').click();
    await bordKnop('Tremulant').click();
    assert.deepEqual(await opdrachten(), [['tremulant', 'Manuaal', true], ['tremulant', 'Manuaal', false]], 'bord: klik op de tremulant');
    await veeg('Register r1', 'Tremulant');
    assert((await gewisseld()).includes('r1'));
    assert.deepEqual(await opdrachten(), [['tremulant', 'Manuaal', true]], 'bord: van register naar tremulant');
    await page.keyboard.down('Shift');
    await veeg('Register r1', 'Register r3');
    await page.keyboard.up('Shift');
    assert.deepEqual([await gewisseld(), await opdrachten()], [[], []], 'bord: Shift+slepen schakelt en verplaatst niets');
    assert.equal(await page.evaluate(() => localStorage.getItem('jm-orgue-stop-order-koppel-orgel')), null);
    await veeg('Vogel', 'Klokje');
    assert.deepEqual(await opdrachten(), [['effect', 'Vogel', true], ['effect', 'Klokje', true]], 'bord: effectknoppen onder het bord');
    await veeg('Klokje', 'Vogel');
    await opdrachten(); await klikken();
    // Vinger: zijwaarts over de koppels.
    const cdp = await page.context().newCDPSession(page);
    const [a, b] = [await plek('Koppel een'), await plek('Koppel drie')];
    const stappen = 24, vinger = (type, i) => cdp.send('Input.dispatchTouchEvent', { type,
      touchPoints: type === 'touchEnd' ? [] : [{ x: a[0] + (b[0] - a[0]) * i / stappen, y: a[1] + (b[1] - a[1]) * i / stappen }] });
    await vinger('touchStart', 0);
    for (let i = 1; i <= stappen; i++) await vinger('touchMove', i);
    await vinger('touchEnd');
    await page.waitForTimeout(60);
    assert.deepEqual(await gewisseld(), ['k1', 'k2', 'k3'], 'bord: vegen met de vinger zet de koppels weer uit');
    // Op en neer: schuift het scherm, dan scrollt de vinger; past alles, dan schakelt hij de knoppen onder elkaar.
    if (!metTremulant) for (const past of [false, true]) {
      await page.evaluate(async past => {
        const s = window.fixture, p = s.bord.pages[0];
        p.elements = p.elements.filter(e => e.kind === 'stop');
        p.elements.forEach((e, i) => { e.x = 40; e.y = 40 + i * 110; });
        p.height = 420;
        document.querySelector('#vulling')?.remove();
        document.querySelector('main').style.overflow = 'auto';
        document.querySelector('main').insertAdjacentHTML('beforeend', past ? '' : '<div id="vulling" style="height:2000px"></div>');
        s.maak();
      }, past);
      await page.setViewportSize({ width: 1440, height: past ? 2400 : 900 });
      await bordKnop('Register r1').waitFor();
      await page.waitForTimeout(150);
      assert.equal(await bordKnop('Register r1').evaluate(e => getComputedStyle(e).touchAction), past ? 'none' : 'pan-y');
      const [boven, onder] = [await plek('Register r1'), await plek('Register r3')];
      assert(onder[1] - boven[1] > 100, 'proefbord staat niet onder elkaar');
      const tik = (type, i) => cdp.send('Input.dispatchTouchEvent', { type,
        touchPoints: type === 'touchEnd' ? [] : [{ x: boven[0], y: boven[1] + (onder[1] - boven[1]) * i / stappen }] });
      await tik('touchStart', 0);
      for (let i = 1; i <= stappen; i++) await tik('touchMove', i);
      await tik('touchEnd');
      await page.waitForTimeout(80);
      const uit = await gewisseld();
      if (past) assert.deepEqual(uit, ['r1', 'r2', 'r3'], 'bord: op en neer vegen als alles past');
      else assert(uit.length < 3, 'bord: op een schuivend scherm blijft op en neer scrollen, geschakeld: ' + uit);
    }
    await page.setViewportSize({ width: 1440, height: 900 });
    console.log('OK eigen bord', metTremulant ? 'met tremulant op het bord' : 'met tremulant onder het bord');
  }
  await page.evaluate(oud => {
    localStorage.clear();
    for (const [k, v] of Object.entries(oud)) localStorage.setItem(k, v);
    window.fixture.bord = null; window.fixture.maak();
  }, bewaard);
  await page.evaluate(() => window.fixture.c.$set({ activeView: 'orgel-instellingen' }));
  await page.locator('.instellingen-nav-knop').last().click();
  const rijen = page.locator('.sort-row[data-sort-div="koppels:Manuaal"]');
  await rijen.last().getByText('▲').click();
  assert.deepEqual(await rijen.locator('.sort-name').allTextContents(), ['Koppel twee', 'Koppel een', 'Koppel drie']);
  console.log('OK sorteerlijst');
  assert.deepEqual(errors, []);
} finally {
  await browser?.close();
  await server.close();
}
