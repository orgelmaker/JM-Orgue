// Start the main application twice with an actual browser profile and simulated USB ports.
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
  const context = await browser.newContext({ locale: 'nl-NL' });
  const errors = [];
  async function openApp(initialPorts) {
    const page = await context.newPage();
    page.on('pageerror', e => { errors.push(String(e)); console.error(e); });
    page.setDefaultTimeout(12000);
    await page.route(/https:\/\//, route => route.abort());
    await page.route('**/midi-test', r => r.fulfill({ contentType: 'text/html', body: '<!doctype html><main></main>' }));
    await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/midi-test`);
    await page.evaluate(async ports => {
    const { monteer } = await import('/monteer.js');
      const { mockIPC, mockWindows } = await import('/node_modules/@tauri-apps/api/mocks.js');
      const s = window.fixture = { ports, connections: [], connected: false, scans: 0 };
      mockWindows('main');
      mockIPC(async (command, args) => {
        switch (command) {
          case 'get_interface_mode': return { mode: 'normal', show_upgrade_hint: false };
          case 'get_midi_devices': s.scans++; return s.ports.map(name => ({ name, is_input: true }));
          case 'connect_midi': s.connections.push(args.deviceName); s.connected = true; break;
          case 'connect_all_midi': s.connections.push('all'); s.connected = s.ports.length > 0; return s.ports.length;
          case 'get_status': return { midi_connected: s.connected, audio_ready: true };
          case 'list_audio_hosts': case 'list_output_devices': case 'get_midi_mappings': return [];
          case 'get_audio_output_prefs': return {};
          case 'get_organ_info': return null;
          case 'plugin:app|version': return '0.0.0';
          default: throw Error('Unavailable in MIDI fixture: ' + command);
        }
      }, { shouldMockEvents: true });
      const { default: App } = await import('/src/App.svelte');
      monteer(App, { target: document.querySelector('main') });
    }, initialPorts);
    await page.waitForFunction(() => window.fixture.scans > 0);
    await page.keyboard.press('F3');
    await page.getByTestId('basic-next').click();
    return page;
  }
  async function waitForRescan(page, ports) {
    const scans = await page.evaluate(ports => {
      const f = window.fixture;
      f.ports = ports;
      return f.scans;
    }, ports);
    await page.waitForFunction(scans => window.fixture.scans > scans, scans);
  }

  let page = await openApp(['Manual', 'Pedal']);
  const log = () => page.evaluate(() => window.fixture.connections);
  assert.deepEqual(await log(), ['all']);
  await waitForRescan(page, ['Manual', 'New pedal']);
  await page.waitForFunction(() => window.fixture.connections.length === 2);
  assert.deepEqual(await log(), ['all', 'all']);
  await page.locator('#basic-input').selectOption('Manual');
  await page.waitForFunction(() => localStorage.getItem('jm-orgue-midi-input') === 'Manual');
  await waitForRescan(page, ['Manual', 'Other controller']);
  assert.deepEqual(await log(), ['all', 'all', 'Manual']);
  console.log('OK automatic connects all inputs including a same-size hot swap; selecting one ignores unrelated hotplug');
  await page.close();

  page = await openApp(['Other controller']);
  assert.deepEqual(await log(), []);
  assert.equal(await page.locator('#basic-input').inputValue(), 'Manual');
  await waitForRescan(page, ['Manual', 'Other controller']);
  await page.waitForFunction(() => window.fixture.connections.includes('Manual'));
  assert.deepEqual(await log(), ['Manual']);
  await waitForRescan(page, ['Other controller']);
  await waitForRescan(page, ['Manual', 'Other controller']);
  await page.waitForFunction(() => window.fixture.connections.length === 2);
  assert.deepEqual(await log(), ['Manual', 'Manual']);
  await page.locator('#basic-input').selectOption('all');
  await page.waitForFunction(() => localStorage.getItem('jm-orgue-midi-input') === 'all');
  await page.close();
  page = await openApp(['Manual', 'Other controller']);
  assert.deepEqual(await log(), ['all']);
  assert.deepEqual(errors, []);
  console.log('OK remembered offline port never falls back to others; reconnects after restart and replug; all-inputs choice survives next startup');
} finally {
  try { await browser?.close(); } finally { await server.close(); }
}
