// Real Svelte controls in headless Chromium, with synthetic audio and MIDI devices.
import { monteerPlugin } from './svelte_monteer.mjs';
import assert from 'node:assert/strict';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const ui = fileURLToPath(new URL('../ui/', import.meta.url));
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
  const page = await browser.newPage({ locale: 'nl-NL' });
  page.setDefaultTimeout(7500);
  const errors = [];
  page.on('pageerror', e => errors.push(String(e)));
  await page.route('**/basic-test', r => r.fulfill({ contentType: 'text/html', body: '<!doctype html><main></main>' }));
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/basic-test`);
  await page.evaluate(async () => {
    const { monteer } = await import('/monteer.js');
    const [{ mockIPC }, { default: BasicSettings }] = await Promise.all([
      import('/node_modules/@tauri-apps/api/mocks.js'), import('/src/components/BasicSettings.svelte'),
    ]);
    const organ = { id: 'organ-A', divisions: [{ name: 'Hoofdwerk' }, { name: 'Pedaal' }],
      acoustics: { valid: true, enclosures: [{ name: 'Zwelkast', swell_name: 'enclosure:42' }] } };
    const state = window.fixture = { tone: [], maps: [], inputs: [], swells: [], finished: [], output: 'Speakers', applyCount: 0 };
    state.profiles = { speakers: { Hoofdwerk: [1, 8], Pedaal: [] }, headphones: { Hoofdwerk: [0, 1], Pedaal: [1] } };
    state.profile = 'speakers';
    mockIPC(async (command, args) => {
      if (command === 'set_output_test_signal') { state.tone.push(args.channel); return; }
      if (command === 'learn_keyboard_note') return new Promise(resolve => { state.note = resolve; });
      throw new Error('Unexpected IPC: ' + command);
    });
    state.mount = (withOrgan = true) => {
      state.component?.$destroy();
      const component = state.component = monteer(BasicSettings, { target: document.querySelector('main'), props: {
        organInfo: withOrgan ? structuredClone(organ) : null,
        audioDevices: [{ name: 'Speakers' }, { name: 'Hoofdtelefoon' }],
        selectedAudioDevice: state.output, audioRunning: true, testChannel: 2,
        audioChannels: 5, activeProfile: state.profile, divisionOutputChannels: structuredClone(state.profiles[state.profile]),
        routesReady: true, saveDivisionOutputs: async (division, channels) => {
          if (state.routeError) throw Error(state.routeError);
          state.profiles[state.profile][division] = channels;
          component.$set({ divisionOutputChannels: structuredClone(state.profiles[state.profile]) });
        },
        applyAudioOutput: async () => { state.applyCount++; return state.outputResult || 'ok'; },
        midiDevices: [{ name: 'Speeltafel', is_input: true }, { name: 'Uitgang', is_input: false }],
        selectedMidiDevice: 'all', midiConnected: true, midiMapByDiv: { Pedaal: { channel: 1, transpose: -12 } },
        learnSwell: id => state.swells.push(id), finish: id => state.finished.push(id ?? null),
      } });
      component.$on('selectAudioDevice', ({ detail }) => { state.output = detail; component.$set({ selectedAudioDevice: detail }); });
      component.$on('connectMidi', ({ detail }) => { state.inputs.push(detail); component.$set({ selectedMidiDevice: detail }); });
      component.$on('refreshRoutes', () => { state.requestedRecovery = 'read'; });
      component.$on('reloadOrgan', () => { state.requestedRecovery = 'reload'; });
      component.$on('setMidiMapping', ({ detail }) => {
        state.maps.push(detail);
        component.$set({ midiMapByDiv: { [detail.division]: detail } });
      });
    };
    state.mount();
  });

  const next = page.getByTestId('basic-next'), play = page.getByTestId('basic-play');
  const tone = page.getByTestId('basic-test-tone'), inputs = page.locator('#basic-input');
  const manual = page.locator('[data-division="Hoofdwerk"]'), pedalRoute = page.locator('[data-division="Pedaal"]');
  const pair = (row, start) => row.locator(`[data-output-start="${start}"]`);
  const single = (row, channel) => row.locator(`[data-output-channel="${channel}"]`);
  const routes = () => page.evaluate(() => window.fixture.profiles.speakers);
  assert(await pair(manual, 0).evaluate(input => input.indeterminate));
  assert.equal((await pair(manual, 4).locator('..').innerText()).trim(), '5');
  assert.equal(await pedalRoute.getByTestId('basic-output-default').getAttribute('aria-pressed'), 'true');
  await pair(manual, 2).click();
  await pair(manual, 4).click();
  assert.deepEqual(await routes(), { Hoofdwerk: [1, 2, 3, 4, 8], Pedaal: [] });
  await pair(pedalRoute, 0).click();
  await pair(pedalRoute, 2).click();
  await pair(pedalRoute, 0).click();
  assert.deepEqual(await routes(), { Hoofdwerk: [1, 2, 3, 4, 8], Pedaal: [2, 3] });
  await page.evaluate(() => { window.fixture.routeError = 'Geen verbinding'; });
  await pair(pedalRoute, 4).click();
  await page.getByRole('alert').filter({ hasText: 'Geen verbinding' }).waitFor();
  assert(!(await pair(pedalRoute, 4).isChecked()));
  await page.evaluate(() => { window.fixture.routeError = ''; });
  await pedalRoute.locator('summary').click();
  await single(pedalRoute, 2).click();
  assert(await pair(pedalRoute, 2).evaluate(input => input.indeterminate));
  await page.evaluate(() => { window.fixture.profile = 'headphones'; window.fixture.mount(); window.fixture.component.$set({ audioChannels: 2 }); });
  assert(await pair(manual, 0).isChecked());
  assert(await pair(pedalRoute, 0).evaluate(input => input.indeterminate));
  await pedalRoute.locator('summary').click();
  await single(pedalRoute, 0).click();
  await single(pedalRoute, 1).click();
  assert.deepEqual(await page.evaluate(() => window.fixture.profiles.headphones.Pedaal), [0]);
  await page.evaluate(() => { window.fixture.profile = 'speakers'; window.fixture.mount(); });
  assert(await pair(manual, 2).isChecked());
  assert(await pair(pedalRoute, 2).evaluate(input => input.indeterminate));
  assert.deepEqual(await routes(), { Hoofdwerk: [1, 2, 3, 4, 8], Pedaal: [3] });
  await manual.getByTestId('basic-output-default').click();
  assert.deepEqual(await routes(), { Hoofdwerk: [], Pedaal: [3] });
  assert.equal(await manual.getByTestId('basic-output-default').getAttribute('aria-pressed'), 'true');
  await page.evaluate(() => { window.fixture.component.$set({ audioRunning: false, audioChannels: 0 }); });
  assert(await page.getByTestId('basic-output-routing').isVisible());
  assert.equal(await page.locator('[data-output-start]').count(), 0);
  await page.evaluate(() => { window.fixture.component.$set({ audioRunning: true, audioChannels: 5 }); });
  await page.evaluate(() => { window.fixture.component.$set({ routeReadError: 'Kanalen niet leesbaar', routesReady: false }); });
  assert(await pair(manual, 0).isDisabled());
  await page.getByRole('button', { name: 'Opnieuw', exact: true }).click();
  assert.equal(await page.evaluate(() => window.fixture.requestedRecovery), 'read');
  await page.evaluate(() => { window.fixture.component.$set({ routingNeedsReload: true }); });
  await page.getByRole('button', { name: 'Orgel opnieuw laden' }).click();
  assert.equal(await page.evaluate(() => window.fixture.requestedRecovery), 'reload');
  await page.evaluate(() => { window.fixture.component.$set({ routeReadError: '', routingNeedsReload: false, routesReady: true }); });
  console.log('OK division routing: stereo pairs, odd final channel, individual L/R, pedal, defaults, inactive outputs, failed writes, profile reload and stopped audio');
  await page.locator('#basic-output').selectOption('Hoofdtelefoon');
  await page.evaluate(() => { window.fixture.outputResult = 'busy'; });
  await next.click();
  await page.getByRole('alert').waitFor();
  assert(await next.isVisible());
  assert.deepEqual(await page.evaluate(() => window.fixture.tone), []);
  await page.evaluate(() => { window.fixture.outputResult = 'ok'; });
  await tone.click();
  await page.waitForFunction(() => window.fixture.tone.length === 2);
  assert.deepEqual(await page.evaluate(() => [window.fixture.output, window.fixture.tone]), ['Hoofdtelefoon', [2, null]]);
  await next.click();
  assert.equal(await page.evaluate(() => window.fixture.applyCount), 2);
  console.log('OK audio failure keeps step open, retry applies selected output, test tone stops automatically');

  assert.deepEqual(await inputs.locator('option').allTextContents(), ['Alle MIDI-ingangen', 'Speeltafel']);
  await inputs.selectOption('Speeltafel');
  await inputs.selectOption('all');
  assert.deepEqual(await page.evaluate(() => window.fixture.inputs), ['Speeltafel', 'all']);
  const pedal = page.locator('.row').filter({ hasText: 'Pedaal' });
  await pedal.getByRole('button').click();
  await page.waitForFunction(() => !!window.fixture.note);
  assert(await play.isDisabled());
  await page.evaluate(() => { window.fixture.note(null); window.fixture.note = null; });
  await page.getByRole('alert').waitFor();
  assert.deepEqual(await page.evaluate(() => window.fixture.maps), []);
  await pedal.getByRole('button').click();
  await page.waitForFunction(() => !!window.fixture.note);
  await page.evaluate(() => { window.fixture.note([5, 40]); window.fixture.note = null; });
  await page.waitForFunction(() => window.fixture.maps.length === 1);
  assert.deepEqual(await page.evaluate(() => window.fixture.maps[0]), { division: 'Pedaal', channel: 5, transpose: -12 });
  await pedal.getByText('Kanaal 6').waitFor();
  await page.locator('summary').click();
  await page.locator('.row').filter({ hasText: 'Zwelkast' }).getByRole('button').click();
  assert.deepEqual(await page.evaluate(() => window.fixture.swells), ['enclosure:42']);
  await page.getByRole('button', { name: 'Terug' }).click();
  assert.equal(await page.locator('#basic-output').inputValue(), 'Hoofdtelefoon');
  await next.click();
  await play.click();
  assert.deepEqual(await page.evaluate(() => window.fixture.finished), ['organ-A']);
  console.log('OK MIDI selection, timeout and retry, one-note pedal mapping preserves transpose, optional swell, back and play');

  await pedal.getByRole('button').click();
  await page.waitForFunction(() => !!window.fixture.note);
  await page.evaluate(() => { window.fixture.mount(false); window.fixture.note([8, 41]); window.fixture.note = null; });
  await page.evaluate(() => { window.fixture.component.$set({ audioDevices: [], midiDevices: [], midiConnected: false }); });
  assert(await tone.isDisabled());
  await next.click();
  assert.equal(await page.locator('.row').count(), 0);
  assert.equal(await play.textContent(), 'Open Orgel Bibliotheek');
  await play.click();
  assert.deepEqual(await page.evaluate(() => [window.fixture.finished, window.fixture.maps.length]), [['organ-A', null], 1]);
  assert.deepEqual(errors, []);
  console.log('OK stale MIDI note ignored after leaving, empty library and no devices allow opening the library');
} finally {
  try { await browser?.close(); } finally { await server.close(); }
}
