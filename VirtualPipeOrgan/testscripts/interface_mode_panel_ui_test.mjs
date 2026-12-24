// Test the secondary register window and the main console's mode switching.
// Production components run in headless Chromium with Tauri mocks and a synthetic organ.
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
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  page.on('pageerror', e => { errors.push(String(e)); console.error(e); });
  page.setDefaultTimeout(10000);
  await page.route('**/panel-test', r => r.fulfill({ contentType: 'text/html', body: '<!doctype html><main></main>' }));
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/panel-test#panel&n=2`);
  await page.evaluate(async () => {
    const { monteer } = await import('/monteer.js');
    const [{ mockIPC, mockWindows }, { listen, emit }, { savePanelState }, { default: Panel }] = await Promise.all([
      import('/node_modules/@tauri-apps/api/mocks.js'), import('/node_modules/@tauri-apps/api/event.js'),
      import('/src/lib/panelState.js'), import('/src/components/PanelApp.svelte'),
    ]);
    const stop = { id: 'principal', name: 'Prestant', pitch_feet: 8, drawn: false, midi_action_code: 140 };
    const perspectives = [
      { name: 'front', gain_db: -4, enabled: true, loaded: true },
      { name: 'rear', gain_db: -9, enabled: true, loaded: true },
    ];
    const organ = { id: 'two-screen.organ', name: 'Testorgel', divisions: [{ name: 'Manuaal', stops: [stop] }], couplers: [], perspectives };
    const { defaultConsoleLayout, consoleLayoutError, missingConsoleTargets } = await import('/src/lib/consoleLayout.js');
    const originalLayout = defaultConsoleLayout(organ, { name: 'Original design' });
    originalLayout.enabled = false;
    const recording = { recording: false, seconds: 0 };
    const state = window.fixture = { requests: 0, toggleCount: 0, midiRecording: false, playerState: 'stopped',
      mixWrites: [], listeningPosition: 0.39, midiRefreshes: 0, directMidiConnections: 0,
      savedLayout: originalLayout, confirmAnswers: [], saveAttempts: 0, panelRoute: [],
      sendProfile: switching => emit('jm-orgue:profile-switch-state', { switching, active: 'speakers' }),
      setMode: mode => emit('jm-orgue:interface-mode-changed', mode) };
    mockWindows('panel-2', 'main');
    mockIPC(async (command, args) => {
      switch (command) {
        case 'get_interface_mode': return new Promise(resolve => { state.releaseInitialMode = () => resolve({ mode: 'normal' }); });
        case 'get_organ_info': return structuredClone(organ);
        case 'get_status': return { audio_running: true, midi_connected: true, voice_count: 7, channels: 4 };
        case 'get_division_output_channels': return [state.panelRoute];
        case 'set_division_output_channels': state.panelRoute = [...args.channels]; return;
        case 'get_listening_axis': return ['front', 'rear'];
        case 'get_listening_position': return state.listeningPosition;
        case 'get_and_clear_misc_cc_pending': return {};
        case 'get_console_layout': return structuredClone(state.savedLayout);
        // Sinds dialoogplugin 2.7 loopt confirm() via message en komt het opschrift van de gekozen knop terug.
        case 'plugin:dialog|message': {
          if (!state.confirmAnswers.length) throw Error('Unexpected confirmation');
          const [ok, cancel] = args.buttons?.OkCancelCustom ?? ['Ok', 'Cancel'];
          return state.confirmAnswers.shift() ? ok : cancel;
        }
        case 'set_console_layout':
          if (args.organId !== organ.id || consoleLayoutError(args.layout) || missingConsoleTargets(args.layout, organ).length) {
            throw Error('Invalid organ or layout');
          }
          state.saveAttempts++;
          if (state.failSave) throw Error('Test write failure');
          if (state.holdSave) await new Promise(resolve => { state.finishSave = resolve; });
          state.savedLayout = structuredClone(args.layout);
          return {};
        case 'set_listening_position':
          state.mixWrites.push(command);
          state.listeningPosition = args.pos;
          return;
        case 'set_perspective_gain':
          state.mixWrites.push(command);
          perspectives.find(p => p.name === args.name).gain_db = args.gainDb;
          return;
        case 'set_perspective_enabled':
          state.mixWrites.push(command);
          perspectives.find(p => p.name === args.name).enabled = args.enabled;
          return false;
        case 'toggle_stop':
          if (args.stopId !== stop.id) throw Error('Unexpected stop');
          stop.drawn = !stop.drawn;
          state.toggleCount++;
          return;
        case 'start_recording': recording.recording = true; return 'demo.mp3';
        case 'stop_recording': recording.recording = false; return { ...recording };
        case 'get_recording_status': return { ...recording };
        case 'start_midi_recording': state.midiRecording = true; return;
        case 'stop_midi_recording': state.midiRecording = false; return 4;
        case 'midi_recording_status': return { recording: state.midiRecording, seconds: 0, event_count: 4 };
        case 'suggest_midi_recording_path': case 'plugin:dialog|save': return 'demo.mid';
        case 'save_midi_recording': state.savedMidi = args.path; return;
        case 'plugin:dialog|open': return 'chorale.mid';
        case 'midi_player_scan_channels': return [{ channel: 1, note_count: 4, low: 60, high: 67 }];
        case 'midi_play_file': state.playedFile = args.path; state.playerState = 'playing'; return;
        case 'midi_stop_playback': state.playerState = 'stopped'; return;
        case 'midi_player_status': return { state: state.playerState, position_ms: 0, duration_ms: 800, loaded: true };
        case 'get_midi_devices': return [{ name: 'Test keyboard', is_input: true }];
        case 'connect_midi': state.directMidiConnections++; return;
        case 'get_midi_mappings': case 'list_audio_hosts': case 'list_output_devices': return [];
        case 'get_audio_output_prefs': return {};
        case 'plugin:app|version': return 'test';
        default: throw Error('Unavailable in panel fixture: ' + command);
      }
    }, { shouldMockEvents: true });
    await listen('jm-orgue:open-basic-settings', () => state.requests++);
    await listen('jm-orgue:division-channels-changed', ({ payload }) => { state.channelEvent = payload; });
    await listen('jm-orgue:select-midi-input', ({ payload }) => {
      state.requestedMidiInput = payload;
      emit('jm-orgue:midi-input-changed', payload);
    });
    await listen('jm-orgue:refresh-midi-inputs', () => state.midiRefreshes++);
    savePanelState(organ.id, 2, { showHeader: true, divisions: ['Manuaal'] });
    const panel = monteer(Panel, { target: document.querySelector('main') });
    state.mountMainConsole = async () => {
      panel.$destroy();
      const { default: Console } = await import('/src/components/Console.svelte');
      const console = monteer(Console, { target: document.querySelector('main'),
        props: { organInfo: organ, activeView: 'orgel', showOrganBrowser: false, simpleMode: false } });
      state.setConsoleMode = simpleMode => console.$set({ simpleMode });
      state.openBuilder = () => console.$set({ simpleMode: false, activeView: 'consolebouwer' });
      state.requestNormal = async () => {
        const allowed = await console.allowModeChange();
        if (allowed) console.$set({ simpleMode: true, activeView: 'orgel' });
        return allowed;
      };
    };
  });
  await page.waitForFunction(() => window.fixture.releaseInitialMode !== undefined);
  const advanced = page.locator('.indeling-wrap');
  const menuButton = page.locator('.midi-knop-groep [aria-haspopup="menu"]');
  const stop = page.locator('.stop-knob[data-knob-idx="0"]').first();
  await stop.waitFor();
  assert.equal(await advanced.count(), 0);
  await page.evaluate(() => window.fixture.setMode('pro'));
  await advanced.waitFor();
  await page.evaluate(() => window.fixture.releaseInitialMode());
  await page.waitForTimeout(100);
  assert(await advanced.isVisible());
  console.log('OK newer mode event wins over a delayed preference read');

  await page.keyboard.press('F3');
  await page.locator('.instellingen-view').waitFor();
  await page.getByRole('button', { name: 'MIDI', exact: true }).click();
  const keyboard = page.locator('.device-item').filter({ hasText: 'Test keyboard' });
  await keyboard.click();
  await page.waitForFunction(() => window.fixture.requestedMidiInput === 'Test keyboard');
  await page.locator('.device-item.selected').filter({ hasText: 'Test keyboard' }).waitFor();
  await page.locator('.settings-block').filter({ has: page.locator('#sec-settings-midi_input') }).locator('button').first().click();
  await page.waitForFunction(() => window.fixture.midiRefreshes === 1);
  assert.equal(await page.evaluate(() => window.fixture.directMidiConnections), 0);
  console.log('OK panel forwards MIDI selection and refresh to the main window and reflects its confirmed device');
  await page.keyboard.press('F2');
  await page.locator('.instellingen-nav-knop').filter({ hasText: /routing/i }).first().click();
  const channel = page.locator('.midi-mapping-row').filter({ hasText: 'Manuaal' }).locator('.ch-chip input').first();
  await channel.waitFor();
  await page.evaluate(() => window.fixture.sendProfile(true));
  assert(await channel.isDisabled());
  await page.evaluate(() => window.fixture.sendProfile(false));
  await channel.click();
  await page.waitForFunction(() => window.fixture.channelEvent);
  assert.deepEqual(await page.evaluate(() => window.fixture.channelEvent),
    { organId: 'two-screen.organ', profile: 'speakers', division: 'Manuaal', channels: [0] });
  console.log('OK secondary Pro routing waits for a profile switch and identifies the changed division for the main window');
  await page.evaluate(() => window.fixture.setMode('normal'));
  await stop.waitFor();
  assert.equal(await advanced.count(), 0);
  assert.equal(await page.locator('.instellingen-view,.shutdown-btn,.midi-record-btn').count(), 0);
  assert.equal(await page.getByTestId('interface-mode').count(), 0);
  await page.keyboard.press('F2');
  await page.keyboard.press('F3');
  await page.waitForFunction(() => window.fixture.requests === 2);
  assert(await stop.isVisible());
  await stop.click();
  await page.waitForFunction(() => window.fixture.toggleCount === 1);
  assert.equal(await stop.getAttribute('aria-pressed'), 'true');
  await stop.click({ button: 'right' });
  assert.equal(await page.locator('.coupler-context-menu').count(), 0);
  assert(await page.locator('.setzer-bar .set-btn').isVisible());
  console.log('OK panel leaves Pro settings, forwards basic settings to main, and remains playable');

  await menuButton.click();
  const mp3 = page.getByRole('menuitem', { name: /MP3/ });
  assert(await page.getByRole('menuitem', { name: /MIDI ·/ }).isVisible());
  assert.equal(await page.locator('.midi-route').count(), 0);
  await mp3.click();
  await page.locator('.midi-knop-groep button.recording').waitFor();
  await menuButton.click();
  await mp3.click();
  await page.locator('.midi-knop-groep button.recording').waitFor({ state: 'detached' });
  console.log('OK grouped recording menu starts and stops MP3');
  await menuButton.click();
  const midiRecord = page.getByRole('menuitem', { name: /MIDI ·/ });
  await midiRecord.click();
  await page.waitForFunction(() => window.fixture.midiRecording);
  await menuButton.click();
  await midiRecord.click();
  await page.waitForFunction(() => window.fixture.savedMidi === 'demo.mid');
  await menuButton.click();
  assert(await page.getByRole('menuitem', { name: /demo\.mid/ }).isVisible());
  await page.getByRole('menuitem', { name: /MIDI/, exact: false }).filter({ hasNotText: / · / }).click();
  await menuButton.click();
  const play = page.getByRole('menuitem', { name: /chorale\.mid/ });
  await play.click();
  await page.waitForFunction(() => window.fixture.playedFile === 'chorale.mid' && window.fixture.playerState === 'playing');
  await menuButton.click();
  await play.click();
  await page.waitForFunction(() => window.fixture.playerState === 'stopped');
  console.log('OK grouped recording menu records, saves, opens, plays and stops MIDI');
  assert.deepEqual(await page.evaluate(() => window.fixture.mixWrites), []);
  await page.evaluate(() => window.fixture.mountMainConsole());
  const mixer = page.locator('.persp-mixer-knop');
  const trim = page.locator('.persp-mixer-popover input[type=range]').first();
  const position = page.locator('.luister-positie input');
  await mixer.click();
  await trim.fill('72');
  await page.waitForFunction(() => window.fixture.mixWrites.includes('set_perspective_gain'));
  await page.evaluate(() => { window.fixture.mixWrites.length = 0; window.fixture.setConsoleMode(true); });
  await mixer.waitFor({ state: 'detached' });
  assert.equal(await position.inputValue(), '0.39');
  await page.evaluate(() => window.fixture.setConsoleMode(false));
  await mixer.waitFor();
  if (!(await trim.isVisible())) await mixer.click();
  assert.equal(await trim.inputValue(), '72');
  assert.deepEqual(await page.evaluate(() => window.fixture.mixWrites), []);
  await page.evaluate(() => window.fixture.setConsoleMode(true));
  await position.fill('0.78');
  await page.waitForFunction(() => window.fixture.listeningPosition === 0.78);
  assert.deepEqual(await page.evaluate(() => window.fixture.mixWrites), ['set_listening_position']);
  console.log('OK changing modes preserves the Pro perspective mix; moving the Normal slider writes only the listening position');

  await page.evaluate(() => window.fixture.openBuilder());
  const designName = page.locator('input[maxlength="120"]').first();
  const dirty = page.locator('.draft-state.dirty');
  await designName.waitFor();
  assert.equal(await designName.inputValue(), 'Original design');
  await designName.fill('Revised console');
  await designName.press('Tab');
  await dirty.waitFor();
  const requestNormal = accept => page.evaluate(answer => {
    window.fixture.confirmAnswers.push(answer);
    return window.fixture.requestNormal();
  }, accept);
  assert.equal(await requestNormal(false), false);
  assert(await dirty.isVisible());
  assert.equal(await designName.inputValue(), 'Revised console');
  assert.equal(await page.evaluate(() => window.fixture.saveAttempts), 0);

  await page.evaluate(() => { window.fixture.failSave = true; });
  assert.equal(await requestNormal(true), false);
  await page.getByRole('alert').filter({ hasText: 'Test write failure' }).waitFor();
  assert(await dirty.isVisible());
  assert.equal(await designName.inputValue(), 'Revised console');
  assert.equal(await page.evaluate(() => window.fixture.savedLayout.name), 'Original design');
  assert.equal(await page.evaluate(() => window.fixture.saveAttempts), 1);
  console.log('OK cancel and failed save keep the Console Builder open with its edited design and original stored layout');
  await page.evaluate(() => {
    const state = window.fixture;
    state.failSave = false;
    state.holdSave = true;
    state.confirmAnswers.push(true);
    state.requestInProgress = state.requestNormal();
  });
  await page.waitForFunction(() => !!window.fixture.finishSave);
  assert.equal(await page.evaluate(() => window.fixture.requestNormal()), false);
  assert(await dirty.isVisible());
  await page.evaluate(() => window.fixture.finishSave());
  assert.equal(await page.evaluate(() => window.fixture.requestInProgress), true);
  await page.locator('.orgel-view').waitFor();
  assert.equal(await page.evaluate(() => window.fixture.saveAttempts), 2);
  assert.equal(await page.evaluate(() => window.fixture.savedLayout.name), 'Revised console');
  await page.evaluate(() => window.fixture.openBuilder());
  await designName.waitFor();
  assert.equal(await designName.inputValue(), 'Revised console');
  assert.equal(await dirty.count(), 0);
  assert.equal(await page.evaluate(() => window.fixture.requestNormal()), true);
  assert.equal(await page.evaluate(() => window.fixture.saveAttempts), 2);
  console.log('OK successful retry saves the valid design once, blocks a concurrent switch and reopens cleanly');
  assert.deepEqual(errors, []);
} finally {
  await browser?.close();
  await server.close();
}
