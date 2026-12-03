// The physical MIDI console belongs to the user profile. Division mappings
// (including transpose and ranges) continue to belong to the loaded organ.
const storageKey = 'jm-orgue-midi-input';

export function readMidiInputPreference(storage = localStorage) {
  try { return storage.getItem(storageKey) || 'all'; }
  catch { return 'all'; }
}

export function createMidiInputConnection(invoke, storage = localStorage) {
  let preference = readMidiInputPreference(storage);
  let connectedTarget = null;
  let pending = Promise.resolve();

  // A rescan and a manual selection can overlap. Change live connections
  // and record the successful preference in the same order as the requests.
  function serial(work) {
    const result = pending.then(work);
    pending = result.catch(() => {});
    return result;
  }

  function targetFor(deviceName, devices) {
    const names = devices.filter(d => d.is_input).map(d => d.name);
    if (deviceName === 'all') return names.length ? JSON.stringify(names.sort()) : null;
    return names.includes(deviceName) ? deviceName : null;
  }

  async function connect(deviceName, target) {
    connectedTarget = null;
    if (deviceName === 'all') {
      if (await invoke('connect_all_midi') > 0) connectedTarget = target;
    } else {
      await invoke('connect_midi', { deviceName });
      connectedTarget = target;
    }
  }

  return {
    select(deviceName, devices) {
      return serial(async () => {
        await connect(deviceName, targetFor(deviceName, devices));
        preference = deviceName;
        storage.setItem(storageKey, preference);
      });
    },
    restore(devices, connected, force = false) {
      return serial(async () => {
        const target = targetFor(preference, devices);
        if (!target) {
          // Keep the preferred port even when its USB interface is unplugged.
          connectedTarget = null;
        } else if (force || !connected || target !== connectedTarget) {
          await connect(preference, target);
        }
      });
    },
  };
}
