// Browser phase of basic_output_routing_background_test.py. The app's route
// reads, writes and per-organ autosave use the owned Rust process. Only the
// available output hardware and unrelated desktop services are simulated.
import { monteerPlugin } from './svelte_monteer.mjs';
import assert from 'node:assert/strict';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';
import { setTimeout as delay } from 'node:timers/promises';
const ui = fileURLToPath(new URL('../ui/', import.meta.url));
const strings = ['playwright','chrome','port','pid','profile','organ','attempt'];
const { values } = parseArgs({ options: Object.fromEntries(strings.map(n => [n, { type: 'string' }])) });
const normalized = p => path.resolve(p).toLowerCase();
assert(/^\d+$/.test(values.port) && /^\d+$/.test(values.pid));
async function api(route, body) {
  const res = await fetch('http://127.0.0.1:' + values.port + route, body === undefined ? {} : {
    method: 'POST', headers: {'Content-Type':'application/json'}, body: JSON.stringify(body) });
  assert(res.ok, route + ' returned ' + res.status);
  return res.json();
}
const owner = await api('/test/profile');
assert.equal(owner.process_id, Number(values.pid));
assert.equal(normalized(owner.app_data_dir), normalized(values.profile));
assert.equal(normalized((await api('/organ')).id), normalized(values.organ));
const organ = await api('/organ');
const originalMidi = await api('/midi/mapping');
const { chromium } = await import(values.playwright ? pathToFileURL(path.resolve(values.playwright)).href : 'playwright');
const { createServer } = await import(pathToFileURL(path.join(ui,'node_modules/vite/dist/node/index.js')).href);
const server = await createServer({root:ui,configFile:path.join(ui,'vite.config.js'), plugins: [monteerPlugin],logLevel:'error',
  server:{host:'127.0.0.1',port:0,strictPort:false,hmr:false}});
let browser;
try {
  await server.listen();
  browser = await chromium.launch({executablePath:values.chrome || 'C:/Program Files/Google/Chrome/Application/chrome.exe',headless:true});
  const page = await browser.newPage({locale:'nl-NL',viewport:{width:1440,height:1000}});
  const errors = [];
  page.on('pageerror', e => { errors.push(String(e)); console.error(e); });
  page.setDefaultTimeout(13000);
  await page.route(/https:\/\//, route => route.abort());
  await page.route('**/route-test', route => route.fulfill({contentType:'text/html',body:'<!doctype html><main></main>'}));
  await page.exposeFunction('routeBackend', async (command, args) => {
    switch (command) {
      case 'get_interface_mode': return api('/settings/interface_mode');
      case 'set_interface_mode': return api('/settings/interface_mode', {mode:args.mode});
      case 'get_division_output_channels': return (await api('/division_channels')).divisions.map(d => d.channels);
      // The test API's native reload path shares apply_saved_output_channels_inner with the command.
      case 'apply_saved_output_channels': await api('/dsp/reapply', {}); return;
      case 'set_division_output_channels':
        assert.equal(args.expectedOrganId, organ.id);
        await api('/division_channels', {division:args.division,channels:args.channels,expected_organ_id:args.expectedOrganId});
        return;
      case 'save_current_organ_settings': await api('/settings/save', {}); return;
      default: throw Error('Unexpected routed command ' + command);
    }
  });
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/route-test`);
  await page.evaluate(async organ => {
    const { monteer } = await import('/monteer.js');
    const { mockIPC, mockWindows } = await import('/node_modules/@tauri-apps/api/mocks.js');
    window.fixture = {channelCount:6};
    mockWindows('main');
    mockIPC(async (command, args) => {
      switch(command) {
        case 'get_interface_mode': case 'set_interface_mode': case 'get_division_output_channels':
        case 'set_division_output_channels': case 'apply_saved_output_channels': case 'save_current_organ_settings':
          return window.routeBackend(command, args);
        case 'get_organ_info': return structuredClone(organ);
        case 'get_status': return { audio_running:true, audio_ready:true, organ_loaded:true, channels:window.fixture.channelCount, audio_host:'Test', audio_device:'Interface' };
        case 'get_audio_output_prefs': return {host:'Test',device:'Interface'};
        case 'list_audio_hosts': return ['Test'];
        case 'list_output_devices': return [{name:'Interface',is_default:true,channels:window.fixture.channelCount}];
        case 'get_midi_mappings': case 'get_midi_devices': case 'get_division_ccis': return [];
        case 'get_organ_settings': case 'get_console_layout': return null;
        case 'get_orgel_vlaggen': return {};
        case 'get_division_wind_groups': return [];
        case 'get_num_wind_groups': return 0;
        case 'get_ccis_spread': return [0.7,0.6,false];
        case 'plugin:app|version': return 'test';
        default:
          if (command.startsWith('set_') || command.startsWith('apply_saved_')) return;
          throw Error('Not supplied by routing fixture: ' + command);
      }
    }, {shouldMockEvents:true});
    const {default: App} = await import('/src/App.svelte');
    monteer(App, {target:document.querySelector('main')});
  }, organ);
  const switcher = page.getByTestId('interface-mode');
  await switcher.waitFor();
  await page.locator('.orgel-view').waitFor();
  await page.keyboard.press('F2');
  const routing = page.getByTestId('basic-output-routing');
  await routing.waitFor();
  const row = name => routing.locator('fieldset[data-division="' + name + '"]');
  const pair = (name, start) => row(name).locator('input[data-output-start="' + start + '"]');
  const single = (name, ch) => row(name).locator('input[data-output-channel="' + ch + '"]');
  const initial = values.attempt === '1';
  try { await page.waitForFunction(() => !!document.querySelector('[data-output-start]:enabled')); }
  catch (error) { console.error(await routing.innerText()); throw error; }
  async function checkSaved(expected) {
    const deadline = Date.now() + 7000;
    let actual;
    do {
      actual = Object.fromEntries(((await api('/settings/organ')).division_output_pairs || []).map(d=>[d.division,d.channels]));
      if (JSON.stringify(Object.entries(actual).sort()) === JSON.stringify(Object.entries(expected).sort())) return;
      await delay(120);
    } while (Date.now() < deadline);
    assert.deepEqual(actual, expected);
  }
  const expected = {Pedaal:[0],Manuaal:[0,1,2,3],Positief:[5]};
  if (initial) {
    assert.equal(await pair('Pedaal',2).evaluate(e => e.indeterminate), true);
    assert.equal(await pair('Pedaal',4).evaluate(e => e.indeterminate), true);
    assert(await pair('Manuaal',0).isChecked());
    assert.equal(await pair('Positief',4).evaluate(e => e.indeterminate), true);
    assert.equal(await page.locator('.instellingen-view,.ch-chip,.midi-mapping-row').count(), 0);
    await pair('Pedaal',2).click();
    await checkSaved({Pedaal:[2,3,4,7],Manuaal:[0,1],Positief:[5]});
    console.log('OK Normal reflects partial Pro pairs and keeps an unavailable channel when changing another pair');
    await pair('Manuaal',2).click();
    await checkSaved({Pedaal:[2,3,4,7],Manuaal:[0,1,2,3],Positief:[5]});
    const xy = await switcher.boundingBox();
    await page.mouse.move(xy.x + xy.width/2,xy.y + xy.height/2);
    await page.mouse.down();
    await page.waitForFunction(() => document.querySelector('[data-testid=interface-mode]').dataset.mode === 'pro');
    await page.mouse.up();
    await page.keyboard.press('F2');
    await page.locator('.instellingen-nav-knop').filter({hasText:/routing/i}).first().click();
    const proRow = page.locator('.midi-mapping-row').filter({has:page.locator('.division-label', {hasText:'Manuaal'})});
    const proChips = proRow.locator('.ch-chip input');
    await proChips.first().waitFor();
    assert.deepEqual(await proChips.evaluateAll(nodes => nodes.map(n=>n.checked)),[true,true,true,true,false,false]);
    console.log('OK the Pro channel checkboxes match the route selected in Normal');
    await switcher.focus();
    await page.keyboard.down('Space');
    await page.waitForFunction(() => document.querySelector('[data-testid=interface-mode]').dataset.mode === 'normal');
    await page.keyboard.up('Space');
    await page.evaluate(() => { window.fixture.channelCount = 2; });
    await page.keyboard.press('F2');
    await page.waitForFunction(() => document.querySelectorAll('fieldset[data-division="Pedaal"] [data-output-start]').length === 1);
    await row('Pedaal').getByTestId('basic-output-default').click();
    await checkSaved({Pedaal:[],Manuaal:[0,1,2,3],Positief:[5]});
    await row('Pedaal').locator('summary').click();
    await single('Pedaal',0).click();
    await checkSaved(expected);
    console.log('OK stereo card offers one pair and can route just the pedal to the physical left output');
  } else {
    assert(await pair('Manuaal',0).isChecked());
    assert(await pair('Manuaal',2).isChecked());
    assert.equal(await pair('Pedaal',0).evaluate(e => e.indeterminate), true);
    await row('Pedaal').locator('summary').click();
    assert(await single('Pedaal',0).isChecked());
    assert.equal(await single('Pedaal',1).isChecked(), false);
    await checkSaved(expected);
    console.log('OK fresh frontend and new native process restored the per-division routes');
  }
  assert.deepEqual(await api('/midi/mapping'), originalMidi);
  assert.deepEqual(errors, []);
} finally {
  await browser?.close();
  await server.close();
}
