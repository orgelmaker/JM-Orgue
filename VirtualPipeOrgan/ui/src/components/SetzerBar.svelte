<script>
  import { onMount, onDestroy, createEventDispatcher, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { midiLearn } from '../lib/midiLearn.js';
  import { midiActionTargets } from '../lib/midiActions.js';
  import { t, tx, locale } from '../lib/i18n.js';
  import VolumeRegelaar from './VolumeRegelaar.svelte';

  // Dispatcher voor acties die de parent afhandelt (externalAction: tremulant/EQ/
  // crescendo/afsluiten). Zonder deze dispatcher gaf handleMidiAction een stille
  // ReferenceError in pollMidiTriggers en deden die MIDI-acties niets.
  const dispatch = createEventDispatcher();

  export let organInfo = null;
  export let simpleMode = false;
  export let initialPresets = null; // Presets from library restore
  // Hoofdvolume (dB) voor de schuif rechts in de balk; wijzigingen gaan als
  // event 'volumeChange' naar de Console (0.7.65).
  export let volume = -6;

  // Setzer state (-1 = geen preset actief)
  let currentPreset = -1;
  let setMode = false;
  let memoryLevel = 1; // 1-8 memory levels
  let presets = {}; // { [presetNum]: [stopId1, stopId2, ...] }

  // Kopieer-modus (0.9.27): kopieer de huidige combinatie naar een andere, ook
  // over een blokgrens heen (bv. 9 → 10). De gegevens worden rechtstreeks
  // gekopieerd (geen oproep), zodat de live registratie ongemoeid blijft.
  let copyMode = false;
  let copySource = -1;
  let copyBank = 0;

  // Export functions for App.svelte to read/write presets
  export function getPresets() {
    return presets;
  }

  export function setPresets(data) {
    if (data && typeof data === 'object') {
      presets = data;
      savePresetsToStorage();
    }
  }
  let midiBindings = {}; // { [actionCode]: count }

  // Context menu state
  let contextMenu = null; // { x, y, action }
  // Terugmelding bij het inleren: { action, stand: 'wacht' | 'klaar' | 'niets' | 'fout' }
  let leer = null;
  let leerTimer = null;

  // ---- Eén setzerstand voor alle schermen ----
  // Hoofdvenster en extra schermen hebben elk een eigen setzerbalk. Een
  // wijziging gaat via de backend naar de andere; een balk die in beeld komt
  // haalt eerst de lopende stand op.
  const venster = `${Date.now()}-${Math.random()}`;
  let standOrgel = '';      // orgel waarvoor de stand is opgehaald; pas dan melden
  let gemeldeStand = '';
  let gemeldeData = '';
  let stopStandSeintje = null;

  function neemStandOver(stand) {
    memoryLevel = stand.level;
    currentPreset = stand.preset;
    setMode = stand.set_mode;
    if (setMode) copyMode = false;
    gemeldeStand = JSON.stringify([organId, memoryLevel, currentPreset, setMode]);
    // Een ander scherm kan een combinatie hebben opgeslagen.
    loadPresetsFromKey(keyForLevel(memoryLevel));
  }

  async function haalStandOp(id) {
    let stand = null;
    try { stand = await invoke('get_setzer_state'); } catch (e) {}
    if (vernietigd || id !== organId) return;
    if (stand?.organ === id) neemStandOver(stand);
    standOrgel = id;
  }

  function meldStand(id, level, preset, set, data) {
    if (!id || standOrgel !== id) return;
    const stand = JSON.stringify([id, level, preset, set]);
    const bezet = JSON.stringify(data);
    const alleenData = stand === gemeldeStand;
    // Alleen het hoofdvenster meldt losse wijzigingen van de bezette cijfers.
    if (alleenData && (!consumeMidiTriggers || bezet === gemeldeData)) return;
    gemeldeStand = stand;
    gemeldeData = bezet;
    invoke('report_setzer_state', { organ: id, level, preset, setMode: set, data, bron: venster, alleenData }).catch(() => {});
  }

  function bijOpslagWijziging(e) {
    if (e.key && e.key === storageKey) loadPresetsFromKey(storageKey);
  }

  // Alleen het hoofdvenster consumeert MIDI-preset-triggers: het kanaal is
  // consumerend (try_recv), dus een tweede poller (extra registerpaneel) zou
  // triggers willekeurig "stelen" (auditbevinding 5/10).
  export let consumeMidiTriggers = true;

  // MIDI polling interval
  let pollInterval;
  // Eén lezer tegelijk, en elke actie afgerond vóór de volgende: anders kan een
  // snelle reeks (registers + SET + cijfer) door elkaar lopen.
  const MAX_TRIGGERS_PER_KEER = 256;
  let triggersBezig = false;
  let triggersOpnieuw = false;
  let vernietigd = false;
  let stopTriggerSeintje = null;

  // Action code mapping
  const ACTION_SET = 10;
  const ACTION_GC = 11;
  const ACTION_MINUS1 = 12;
  const ACTION_PLUS1 = 13;
  const ACTION_MINUS10 = 14;
  const ACTION_PLUS10 = 15;
  // Memory level direct-keuze knoppen M1..M8 → action codes 16..23
  const ACTION_M_BASE = 16;

  $: midiActions = midiActionTargets(organInfo);
  $: organId = organInfo?.id || '';
  $: storageKey = organId ? `jm-orgue-presets-${hashCode(organId)}-m${memoryLevel}` : '';
  $: currentBank = currentPreset >= 0 ? Math.floor(currentPreset / 10) : 0;

  function keyForLevel(level) {
    return organId ? `jm-orgue-presets-${hashCode(organId)}-m${level}` : '';
  }

  function switchMemoryLevel(level) {
    // Save current presets first
    savePresetsToStorage();
    memoryLevel = level;
    // NIET via de reactive storageKey laden: die is binnen deze handler nog
    // niet herberekend, waardoor het OUDE niveau geladen werd (audit 8).
    loadPresetsFromKey(keyForLevel(level));
  }

  function loadPresetsFromKey(key) {
    if (!key) return;
    try {
      const saved = localStorage.getItem(key);
      // Leeg niveau = echt leeg — niet de presets van het vorige niveau laten staan.
      presets = saved ? JSON.parse(saved) : {};
    } catch (e) {
      console.warn('Failed to load presets:', e);
      presets = {};
    }
  }

  function hashCode(str) {
    let hash = 0;
    for (let i = 0; i < str.length; i++) {
      const char = str.charCodeAt(i);
      hash = ((hash << 5) - hash) + char;
      hash |= 0;
    }
    return Math.abs(hash).toString(36);
  }

  // Crescendo live state
  let crescEnabled = false;
  let crescStage = 0;
  let crescTotal = 0;
  let crescPollInterval;

  async function pollCrescendoState() {
    try {
      const result = await invoke('get_crescendo_state');
      if (Array.isArray(result) && result.length === 3) {
        crescEnabled = result[0];
        crescStage = result[1];
        crescTotal = result[2];
      }
    } catch (e) {}
  }

  // ---- Volumeschuif: vol of compact (0.7.65) ----
  // De balk loopt niet om en .orgel-view knipt af wat niet past, dus een schuif
  // helemaal rechts zou op een smal scherm als eerste stil verdwijnen. We METEN
  // of hij past (de les van Passend in 0.7.58: niet rekenen): loopt de balk in
  // de volle stand over, dan wordt het een compacte knop met uitklapschuif.
  // Terug naar vol pas als er weer 8px meer ruimte is dan de volle stand
  // nodig had, zodat hij niet heen en weer springt.
  let balkEl;
  let volCompact = false;
  let nodigVol = 0;
  // Breedte van de compacte volumeknop: het nummer blijft daar links van staan.
  let volBreedte = 0;
  async function meetVolumeknop() {
    await tick();
    volBreedte = (volCompact && balkEl?.querySelector('.volume.compact')?.offsetWidth) || 0;
  }
  $: meetVolumeknop(volCompact, volume);
  let balkObserver = null;
  // De balk is een (onzichtbaar) horizontaal schuifvlak, dus scrollWidth is
  // de breedte die de inhoud nodig heeft en clientWidth wat er is.
  async function meetBalk() {
    await tick();
    if (!balkEl) return;
    if (!volCompact) {
      if (balkEl.scrollWidth > balkEl.clientWidth + 1) {
        nodigVol = balkEl.scrollWidth;
        volCompact = true;
      }
    } else if (nodigVol && balkEl.clientWidth >= nodigVol + 8) {
      volCompact = false;
      await tick();
      if (balkEl && balkEl.scrollWidth > balkEl.clientWidth + 1) {
        nodigVol = balkEl.scrollWidth;
        volCompact = true;
      }
    }
  }
  // De inhoud wordt breder met het aantal crescendotrappen en met de taal;
  // de ResizeObserver ziet alleen de balk zelf. Bij een andere inhoud opnieuw
  // beginnen in de volle stand en meten.
  let vorigeInhoud = '';
  $: {
    const inhoud = `${crescTotal}|${$locale}`;
    if (inhoud !== vorigeInhoud) {
      vorigeInhoud = inhoud;
      volCompact = false;
      nodigVol = 0;
      meetBalk();
    }
  }

  // Crescendo-pedaal (continue CC) inleren — direct vanaf de indicator (rechtermuis/long-press).
  // Via de tweefasen-popup van de Console (laagste → hoogste stand, met bereik/inversie);
  // het oude één-fase-pad (learn_crescendo_pedal) leerde zonder bereik en wiste stil de zwelbinding.
  let crescLearning = false;
  function learnCrescendoPedal() {
    dispatch('learnCrescendo');
  }

  onMount(() => {
    loadPresets();
    loadMidiBindingCounts();
    if (consumeMidiTriggers) {
      // Eerst opgespaarde triggers van vóór het mounten WEGGOOIEN: dat waren
      // oude piston-drukken (bv. tijdens een orgel-load) die anders nu in één
      // keer afgespeeld werden (auditbevinding 9).
      triggersBezig = true;
      (async () => {
        try {
          for (let i = 0; i < MAX_TRIGGERS_PER_KEER; i++) {
            const t = await invoke('poll_preset_trigger');
            if (t === null || t === undefined) break;
          }
        } catch (e) {} finally { triggersBezig = false; }
      })();
      // De backend geeft een seintje zodra er een actie klaarstaat. De poll
      // blijft als vangnet en als hartslag voor de afstandsbediening.
      pollInterval = setInterval(pollMidiTriggers, 100);
      listen('jm-orgue:preset-trigger', () => { triggersOpnieuw = true; pollMidiTriggers(); })
        .then((stop) => { if (vernietigd) stop(); else stopTriggerSeintje = stop; })
        .catch(() => {});
    }
    listen('jm-orgue:setzer-stand', ({ payload }) => {
      if (payload.bron !== venster && payload.stand.organ === organId) neemStandOver(payload.stand);
    }).then((stop) => { if (vernietigd) stop(); else stopStandSeintje = stop; }).catch(() => {});
    window.addEventListener('storage', bijOpslagWijziging);
    crescPollInterval = setInterval(pollCrescendoState, 100);
    // Close context menu on click elsewhere
    window.addEventListener('click', closeContextMenu);
    try {
      balkObserver = new ResizeObserver(() => meetBalk());
      if (balkEl) balkObserver.observe(balkEl);
    } catch (e) {}
    meetBalk();
  });

  onDestroy(() => {
    vernietigd = true;
    if (stopTriggerSeintje) stopTriggerSeintje();
    if (stopStandSeintje) stopStandSeintje();
    if (leerTimer) clearTimeout(leerTimer);
    if (leer?.stand === 'wacht') annuleerInleren();
    window.removeEventListener('storage', bijOpslagWijziging);
    if (balkObserver) balkObserver.disconnect();
    if (pollInterval) clearInterval(pollInterval);
    if (crescPollInterval) clearInterval(crescPollInterval);
    window.removeEventListener('click', closeContextMenu);
  });

  // Load presets from localStorage (or from initialPresets if provided)
  function loadPresets() {
    if (initialPresets && Object.keys(initialPresets).length > 0) {
      presets = initialPresets;
      savePresetsToStorage();
      return;
    }
    loadPresetsFromKey(storageKey);
  }

  // Save presets to localStorage
  function savePresetsToStorage() {
    if (!storageKey) return;
    localStorage.setItem(storageKey, JSON.stringify(presets));
  }

  // Load MIDI binding counts from backend
  async function loadMidiBindingCounts() {
    try {
      const bindings = await invoke('get_preset_bindings');
      midiBindings = {};
      for (const b of bindings) {
        midiBindings[b.preset_num] = (midiBindings[b.preset_num] || 0) + 1;
      }
    } catch (e) {
      console.warn('Failed to load MIDI bindings:', e);
    }
  }

  // `organInfo` komt uit een poll en loopt tot 300 ms achter. Bij het opslaan en
  // oproepen telt de stand van nu: die vragen we aan de backend.
  async function actueelOrgel() {
    try {
      const vers = await invoke('get_organ_info');
      if (vers?.divisions && vers.id === organInfo?.id) {
        // Speelgoed is een divisie die alleen de Console kent (buildDisplayOrgan).
        const speelgoed = organInfo.divisions.filter((d) => d.__toy_division);
        return { ...vers, divisions: [...vers.divisions, ...speelgoed] };
      }
    } catch (e) {}
    return organInfo;
  }

  // Get current drawn stop IDs
  function getDrawnStopIds(organInfo) {
    if (!organInfo?.divisions) return [];
    const ids = [];
    for (const div of organInfo.divisions) {
      for (const stop of div.stops) {
        if (stop.drawn) ids.push(stop.id);
      }
    }
    return ids;
  }

  // Get current active coupler IDs
  function getActiveCouplerIds(organInfo) {
    if (!organInfo?.couplers) return [];
    return organInfo.couplers.filter(c => c.active).map(c => c.id);
  }

  // Schakelaars die de orgeldefinitie buiten de combinaties houdt
  // (StoreInGeneralCombinations=N): ze worden niet opgeslagen en een oproep laat
  // hun huidige stand ongemoeid.
  $: buitenStops = new Set(organInfo?.schakelaars?.stops_buiten_combinatie ?? []);
  $: buitenKoppels = new Set(organInfo?.schakelaars?.koppels_buiten_combinatie ?? []);

  // Save current registration to a preset slot — MINUS wat de crescendotrede
  // bijgetrokken heeft (die registers/koppels zijn geen handregistratie).
  async function savePreset(num) {
    let claims = [];
    try { claims = await invoke('get_crescendo_claims'); } catch (e) { claims = []; }
    const claimed = new Set(Array.isArray(claims) ? claims : []);
    const nu = await actueelOrgel();
    const stopIds = getDrawnStopIds(nu).filter(id => !claimed.has(id) && !buitenStops.has(id));
    const couplerIds = getActiveCouplerIds(nu).filter(id => !claimed.has(id) && !buitenKoppels.has(id));
    presets[num] = { stops: stopIds, couplers: couplerIds };
    presets = presets; // trigger reactivity
    savePresetsToStorage();
    currentPreset = num;
    setMode = false;
  }

  // Load a preset (recall registration)
  async function loadPreset(num) {
    currentPreset = num;
    const preset = presets[num];
    // Backward compatible: old format is array, new format is { stops, couplers }
    let stopIds = [];
    let couplerIds = [];
    if (Array.isArray(preset)) {
      stopIds = preset;
    } else if (preset) {
      stopIds = preset.stops || [];
      couplerIds = preset.couplers || [];
    }
    // Buiten de combinaties gehouden schakelaars houden hun huidige stand.
    const nu = buitenStops.size || buitenKoppels.size ? await actueelOrgel() : null;
    if (buitenStops.size) stopIds = [...stopIds.filter(id => !buitenStops.has(id)), ...getDrawnStopIds(nu).filter(id => buitenStops.has(id))];
    if (buitenKoppels.size) couplerIds = [...couplerIds.filter(id => !buitenKoppels.has(id)), ...getActiveCouplerIds(nu).filter(id => buitenKoppels.has(id))];
    try {
      await invoke('set_drawn_stops', { stopIds });
      await invoke('set_active_couplers', { couplerIds });
    } catch (e) {
      console.error('Failed to load preset:', e);
    }
  }

  // Digit button pressed (0-9)
  function digitPressed(d) {
    if (copyMode) {
      copyToTarget(copyBank * 10 + d);
      return;
    }
    const presetNum = currentBank * 10 + d;
    if (setMode) {
      return savePreset(presetNum);
    } else {
      return loadPreset(presetNum);
    }
  }

  // Step through presets by delta
  function stepPreset(delta) {
    if (copyMode) {
      // In kopieer-modus kiezen +10/-10 het DOELblok, zonder iets op te roepen.
      if (delta >= 10) copyBank = Math.min(99, copyBank + 1);
      else if (delta <= -10) copyBank = Math.max(0, copyBank - 1);
      return;
    }
    const base = currentPreset >= 0 ? currentPreset : 0;
    const next = Math.max(0, Math.min(999, base + delta));
    return loadPreset(next);
  }

  // General Cancel - all stops off, all couplers off, reset
  async function generalCancel() {
    if (copyMode) { copyMode = false; return; }
    try {
      await invoke('set_drawn_stops', { stopIds: [] });
      await invoke('set_active_couplers', { couplerIds: [] });
      currentPreset = -1;
    } catch (e) {
      console.error('Failed to general cancel:', e);
    }
  }

  // Toggle SET mode
  function toggleSetMode() {
    setMode = !setMode;
    if (setMode) copyMode = false; // SET en KOP sluiten elkaar uit
  }

  function presetHasData(num) {
    const p = presets[num];
    if (!p) return false;
    if (Array.isArray(p)) return p.length > 0;
    return (p.stops && p.stops.length > 0) || (p.couplers && p.couplers.length > 0);
  }

  // KOP: kopieer-modus aan/uit. De bron is de nu geselecteerde combinatie.
  function toggleCopyMode() {
    if (copyMode) { copyMode = false; return; }
    if (currentPreset < 0 || !presetHasData(currentPreset)) return; // niets te kopiëren
    copySource = currentPreset;
    copyBank = Math.floor(currentPreset / 10);
    copyMode = true;
    setMode = false;
  }

  // Kopieer de brongegevens rechtstreeks naar het doel (geen oproep, dus de live
  // registratie blijft staan) en bewaar. Werkt ook over een blokgrens (9 → 10).
  function copyToTarget(target) {
    const src = presets[copySource];
    if (src && target !== copySource) {
      const stops = Array.isArray(src) ? src.slice() : (src.stops || []).slice();
      const couplers = Array.isArray(src) ? [] : (src.couplers || []).slice();
      presets[target] = { stops, couplers };
      presets = presets; // reactiviteit
      savePresetsToStorage();
      dispatch('presetsChanged'); // → autosave naar de bibliotheek
    }
    copyMode = false;
  }

  // Reactive: which digit (0-9) is active in the current bank (-1 = geen)
  $: activeDigit = currentPreset >= 0 ? currentPreset % 10 : -1;

  // Reactive: has-data flags for each digit in current bank
  $: dataFlags = [0,1,2,3,4,5,6,7,8,9].map(d => {
    const num = currentBank * 10 + d;
    const p = presets[num];
    if (!p) return false;
    // Old format: array of stop IDs
    if (Array.isArray(p)) return p.length > 0;
    // New format: { stops, couplers }
    return (p.stops && p.stops.length > 0) || (p.couplers && p.couplers.length > 0);
  });

  // Voor de andere schermen en de afstandsbediening (GET /state). Vuurt bij
  // elke wijziging van niveau/preset/SET-stand/bezette cijfers.
  $: meldStand(standOrgel && organId, memoryLevel, currentPreset, setMode, dataFlags);

  // Context menu handling
  function showContextMenu(e, actionCode) {
    e.preventDefault();
    contextMenu = {
      x: e.clientX,
      y: e.clientY,
      action: actionCode,
    };
  }

  function showContextMenuAt(actionCode) {
    if (leer?.stand === 'wacht') return; // er loopt al een inleer
    loadMidiBindingCounts(); // een ander scherm of tabblad kan hebben ingeleerd
    // Positie midden op scherm — werkt voor zowel rechtermuis als touch long-press
    contextMenu = {
      x: Math.round(window.innerWidth / 2 - 80),
      y: Math.round(window.innerHeight / 2 - 40),
      action: actionCode,
    };
  }

  function closeContextMenu() {
    contextMenu = null;
  }

  // MIDI Learn
  async function startMidiLearn(actionCode) {
    contextMenu = null;
    const count = midiBindings[actionCode] || 0;
    if (count >= 4) {
      alert(tx('midi.max_signals_alert'));
      return;
    }
    if (leerTimer) clearTimeout(leerTimer);
    leer = { action: actionCode, stand: 'wacht' };
    let stand = 'fout';
    try {
      stand = (await invoke('learn_preset_binding', { presetNum: actionCode })) ? 'klaar' : 'niets';
      await loadMidiBindingCounts();
    } catch (e) {
      console.error('MIDI learn failed:', e);
    }
    if (vernietigd || !leer) return; // geannuleerd
    leer = { action: actionCode, stand };
    leerTimer = setTimeout(() => { leer = null; }, 4000);
  }

  function annuleerInleren() {
    leer = null;
    invoke('cancel_keyboard_note_learn').catch(() => {});
  }

  // Clear MIDI bindings for an action
  async function clearMidiBindings(actionCode) {
    contextMenu = null;
    try {
      await invoke('clear_preset_binding', { presetNum: actionCode });
      midiBindings[actionCode] = 0;
      midiBindings = midiBindings;
    } catch (e) {
      console.error('Failed to clear MIDI bindings:', e);
    }
  }

  // Poll for incoming MIDI preset triggers
  async function pollMidiTriggers() {
    if (triggersBezig) return;
    triggersBezig = true;
    try {
      do {
        triggersOpnieuw = false;
        for (let i = 0; i < MAX_TRIGGERS_PER_KEER && !vernietigd; i++) {
          const triggered = await invoke('poll_preset_trigger');
          if (triggered === null || triggered === undefined) break;
          try { await handleMidiAction(triggered); }
          catch (e) { console.error('MIDI-actie mislukt:', triggered, e); }
        }
      } while (triggersOpnieuw && !vernietigd);
    } catch (e) {
      // Silently ignore poll errors
    } finally {
      triggersBezig = false;
    }
  }

  // Handle a triggered action (from MIDI or UI). Geeft een promise terug als de
  // actie de backend aanspreekt, zodat de poll erop kan wachten.
  function handleMidiAction(actionCode) {
    if (actionCode >= 0 && actionCode <= 9) {
      return digitPressed(actionCode);
    } else if (actionCode === ACTION_SET) {
      toggleSetMode();
    } else if (actionCode === ACTION_GC) {
      return generalCancel();
    } else if (actionCode === ACTION_MINUS1) {
      return stepPreset(-1);
    } else if (actionCode === ACTION_PLUS1) {
      return stepPreset(1);
    } else if (actionCode === ACTION_MINUS10) {
      return stepPreset(-10);
    } else if (actionCode === ACTION_PLUS10) {
      return stepPreset(10);
    } else if (actionCode >= ACTION_M_BASE && actionCode < ACTION_M_BASE + 8) {
      // Direct memory level kiezen: M1..M8
      switchMemoryLevel(actionCode - ACTION_M_BASE + 1);
    } else if (actionCode === 42) {
      // Computer afsluiten (MIDI-leerbaar) — door naar App.svelte voor bevestiging + afsluiten
      dispatch('externalAction', { actionCode });
    } else if (actionCode >= 24 && actionCode < 100) {
      // Tremulant LFO (24..39) + algemene toggles (40..99) — laat parent (Console) het afhandelen
      dispatch('externalAction', { actionCode });
    } else {
      const target = midiActions.get(actionCode);
      if (target?.kind === 'stop') {
        return invoke('toggle_stop', { stopId: target.item.id }).catch(console.error);
      } else if (target?.kind === 'coupler') {
        return invoke('toggle_coupler', { couplerId: target.item.id }).catch(console.error);
      } else if (target?.kind === 'piston') {
        return invoke('piston_druk', { index: target.item.index, ingedrukt: true }).catch(console.error);
      }
    }
  }

  // Reload presets when organ changes
  let prevOrganId = '';
  $: {
    if (organId && organId !== prevOrganId) {
      prevOrganId = organId;
      loadPresets();
      loadMidiBindingCounts();
      currentPreset = -1;
      setMode = false;
      standOrgel = '';
      haalStandOp(organId);
    }
  }
</script>

<div class="setzer-bar" bind:this={balkEl} role="toolbar" aria-label={$t('setzer.aria_toolbar') || 'Setzerbalk'}>
  <!-- SET button -->
  <button
    class="setzer-btn set-btn"
    class:active={setMode}
    on:click={toggleSetMode}
    use:midiLearn={{ disabled: simpleMode, onTrigger: () => showContextMenuAt(ACTION_SET) }}
    title="{$t('setzer.set')}{simpleMode ? '' : ' · ' + $t('setzer.midi_learn_hint')}"
    aria-pressed={setMode}
    aria-label="{$t('setzer.set')}{setMode ? ' (' + ($t('setzer.aria_mode_active') || 'actief') + ')' : ''}"
  >SET</button>

  <!-- KOP: kopieer de huidige combinatie naar een andere (ook over een blokgrens) -->
  <button
    class="setzer-btn kop-btn"
    class:active={copyMode}
    on:click={toggleCopyMode}
    title={$t('setzer.copy')}
    aria-pressed={copyMode}
    aria-label={$t('setzer.copy')}
  >
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <rect x="9" y="9" width="11" height="11" rx="2"/>
      <path d="M5 15V5a2 2 0 0 1 2-2h10"/>
    </svg>
  </button>

  <!-- Digit buttons 0-9 -->
  <div class="setzer-digits">
    {#each [0,1,2,3,4,5,6,7,8,9] as d}
      <button
        class="setzer-btn digit-btn"
        class:active={d === activeDigit && !setMode}
        class:has-data={dataFlags[d]}
        class:set-mode={setMode}
        class:copy-mode={copyMode}
        class:has-midi={midiBindings[d] > 0}
        on:click={() => digitPressed(d)}
        use:midiLearn={{ disabled: simpleMode, onTrigger: () => showContextMenuAt(d) }}
        title="{$t('setzer.preset').replace('{n}', currentBank * 10 + d)}{simpleMode ? '' : ' · ' + $t('setzer.midi_learn_hint')}"
        aria-label="{$t('setzer.preset').replace('{n}', currentBank * 10 + d)}{dataFlags[d] ? ' (' + ($t('setzer.aria_has_data') || 'bezet') + ')' : ''}"
        aria-pressed={d === activeDigit && !setMode}
      >{d}</button>
    {/each}
  </div>

  <!-- Navigation -1/+1 -->
  <div class="setzer-nav">
    <button
      class="setzer-btn nav-btn"
      class:has-midi={midiBindings[ACTION_MINUS1] > 0}
      on:click={() => stepPreset(-1)}
      use:midiLearn={{ disabled: simpleMode, onTrigger: () => showContextMenuAt(ACTION_MINUS1) }}
      title={$t('setzer.prev_preset')}
    >-1</button>
    <button
      class="setzer-btn nav-btn"
      class:has-midi={midiBindings[ACTION_PLUS1] > 0}
      on:click={() => stepPreset(1)}
      use:midiLearn={{ disabled: simpleMode, onTrigger: () => showContextMenuAt(ACTION_PLUS1) }}
      title={$t('setzer.next_preset')}
    >+1</button>
  </div>

  <!-- Bank navigation -10/+10 -->
  <div class="setzer-bank">
    <button
      class="setzer-btn nav-btn"
      class:has-midi={midiBindings[ACTION_MINUS10] > 0}
      on:click={() => stepPreset(-10)}
      use:midiLearn={{ disabled: simpleMode, onTrigger: () => showContextMenuAt(ACTION_MINUS10) }}
      title={$t('setzer.prev_bank')}
    >-10</button>
    <button
      class="setzer-btn nav-btn"
      class:has-midi={midiBindings[ACTION_PLUS10] > 0}
      on:click={() => stepPreset(10)}
      use:midiLearn={{ disabled: simpleMode, onTrigger: () => showContextMenuAt(ACTION_PLUS10) }}
      title={$t('setzer.next_bank')}
    >+10</button>
  </div>

  <!-- Digital display -->
  <div class="setzer-display" style="right: {volBreedte}px" title={$t('setzer.preset_number')}>
    {copyMode ? '>' + String(copyBank * 10).padStart(3, '0') : (currentPreset >= 0 ? String(currentPreset).padStart(3, '0') : '---')}
  </div>

  <!-- General Cancel -->
  <button
    class="setzer-btn gc-btn"
    class:has-midi={midiBindings[ACTION_GC] > 0}
    on:click={generalCancel}
    use:midiLearn={{ disabled: simpleMode, onTrigger: () => showContextMenuAt(ACTION_GC) }}
    title={$t('setzer.general_cancel')}
  >G.C.</button>

  <!-- Memory Level selector -->
  <div class="setzer-memory">
    <span class="memory-label">M</span>
    {#each [1,2,3,4,5,6,7,8] as level}
      <button
        class="setzer-btn memory-btn"
        class:active={memoryLevel === level}
        class:has-midi={midiBindings[ACTION_M_BASE + level - 1] > 0}
        on:click={() => switchMemoryLevel(level)}
        use:midiLearn={{ disabled: simpleMode, onTrigger: () => showContextMenuAt(ACTION_M_BASE + level - 1) }}
        title={$t('setzer.memory').replace('{n}', level)}
        aria-label={$t('setzer.memory').replace('{n}', level)}
        aria-pressed={memoryLevel === level}
      >{level}</button>
    {/each}
  </div>

  <!-- Crescendo indicator: zichtbaar zodra ingesteld (stages > 0), gedimd indien uit.
       Rechtermuis / 3s ingedrukt = crescendo-pedaal (CC) inleren. -->
  {#if crescTotal > 0}
    <div
      class="cresc-indicator"
      class:disabled={!crescEnabled}
      class:learning={crescLearning}
      role="button"
      tabindex="0"
      use:midiLearn={{ disabled: simpleMode, onTrigger: learnCrescendoPedal }}
      title="{$t('settings.crescendo')}: {$t('settings.crescendo_stage')} {crescStage}/{crescTotal}{crescEnabled ? '' : ' ' + $t('setzer.cresc_off')}{simpleMode ? '' : ' · ' + $t('setzer.pedal_learn_hint')}"
    >
      <span class="cresc-label">{$t('setzer.cresc_label')}</span>
      <div class="cresc-leds">
        {#each Array(crescTotal) as _, i}
          <span class="cresc-led" class:active={crescEnabled && i < crescStage}></span>
        {/each}
      </div>
      <span class="cresc-value">{crescStage}/{crescTotal}</span>
    </div>
  {/if}

  <!-- Hoofdvolume, helemaal rechts. -->
  <VolumeRegelaar
    {volume}
    compact={volCompact}
    on:change={(e) => dispatch('volumeChange', e.detail)}
  />
</div>

<!-- Context menu for MIDI learn -->
{#if !simpleMode && contextMenu}
  <div class="setzer-context-menu" style="left: {contextMenu.x}px; top: {contextMenu.y}px;">
    <button on:click={() => startMidiLearn(contextMenu.action)}>
      {$t('midi.learn_title')} ({midiBindings[contextMenu.action] || 0}/4)
    </button>
    {#if midiBindings[contextMenu.action] > 0}
      <button on:click={() => clearMidiBindings(contextMenu.action)}>
        {$t('midi.learn_clear')}
      </button>
    {/if}
  </div>
{/if}

{#if leer}
  <div class="setzer-leer" role="status" data-testid="setzer-leer" class:fout={leer.stand === 'niets' || leer.stand === 'fout'}>
    <span>{leer.stand === 'wacht' ? $t('pistons.learn_prompt') : leer.stand === 'klaar' ? $t('pistons.learned') : $t('pistons.learn_none')}</span>
    {#if leer.stand === 'wacht'}<button on:click={annuleerInleren}>{$t('actions.cancel')}</button>{/if}
  </div>
{/if}

<style>
  .setzer-leer {
    position: fixed;
    left: 50%;
    bottom: 70px;
    transform: translateX(-50%);
    z-index: 10000;
    display: flex;
    align-items: center;
    gap: 0.8rem;
    max-width: calc(100vw - 2rem);
    padding: 0.7rem 1rem;
    background: var(--menu-bg);
    color: var(--menu-text);
    border: 2px solid var(--primary);
    border-radius: 6px;
    box-shadow: 0 4px 16px rgba(0,0,0,0.5);
    font-size: 0.9rem;
  }
  .setzer-leer.fout { border-color: #ff5050; }
  .setzer-leer button {
    padding: 0.35rem 0.8rem;
    border: 1px solid var(--menu-border);
    border-radius: 4px;
    background: transparent;
    color: inherit;
    cursor: pointer;
  }

  .setzer-bar {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    padding: 0.4rem 0.75rem;
    background: var(--setzer-bg);
    border-top: 1px solid var(--setzer-border);
    flex-shrink: 0;
    min-height: 44px;
    /* Past niet alles (smal extra scherm, aanraakscherm), dan knipte
       .orgel-view de rechterkant stil af, en daarmee juist het laatste
       onderdeel. Nu kan de balk horizontaal schuiven (vegen, of shift +
       scrollwiel), zonder zichtbare schuifbalk zodat hij niet hoger wordt, en
       blijft de compacte volumeknop rechts in beeld (position: sticky in
       VolumeRegelaar). */
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }
  .setzer-bar::-webkit-scrollbar {
    display: none;
  }

  .setzer-btn {
    height: 34px;
    min-width: 34px;
    padding: 0 0.5rem;
    border: 1px solid var(--setzer-border-strong);
    border-radius: 3px;
    background: var(--setzer-bg-elevated);
    color: var(--setzer-text);
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
    position: relative;
    font-family: inherit;
  }

  .setzer-btn:hover {
    background: var(--setzer-bg-active);
    color: var(--setzer-text-strong);
    border-color: var(--setzer-border-hover);
  }

  .setzer-btn:active {
    background: var(--setzer-border-strong);
    transform: scale(0.95);
  }

  /* SET button */
  .set-btn {
    background: var(--setzer-set-bg);
    border-color: var(--primary);
    color: var(--setzer-set-text);
    font-weight: 700;
  }

  .set-btn.active {
    background: var(--setzer-set-bg-active);
    color: var(--setzer-set-text-active);
    animation: pulse-gold 1s infinite;
  }

  @keyframes pulse-gold {
    0%, 100% { box-shadow: 0 0 0 0 var(--gold-shadow); }
    50% { box-shadow: 0 0 8px 2px var(--gold-shadow); }
  }

  /* Digit buttons */
  .setzer-digits {
    display: flex;
    gap: 2px;
  }

  .digit-btn {
    min-width: 30px;
    padding: 0;
  }

  .digit-btn.active {
    background: var(--primary-hover);
    color: var(--setzer-set-text-active);
    border-color: var(--primary);
  }

  .digit-btn.has-data::after {
    content: '';
    position: absolute;
    top: 3px;
    right: 3px;
    width: 5px;
    height: 5px;
    background: var(--primary-hover);
    border-radius: 50%;
  }

  .digit-btn.active.has-data::after {
    background: var(--setzer-set-text-active);
  }

  .digit-btn.set-mode {
    border-color: var(--primary);
    animation: pulse-gold 1.2s infinite;
  }

  /* Kopieer-modus (0.9.27): groene rand i.p.v. het goud van SET, zodat de
     twee standen visueel te onderscheiden zijn. */
  .digit-btn.copy-mode {
    border-color: var(--led-green, #4ade80);
  }
  .kop-btn.active {
    border-color: var(--led-green, #4ade80);
    color: var(--led-green, #4ade80);
  }

  /* MIDI indicator */
  .has-midi {
    border-color: var(--midi-indicator) !important;
  }

  .has-midi::before {
    content: '';
    position: absolute;
    bottom: 2px;
    left: 50%;
    transform: translateX(-50%);
    width: 4px;
    height: 4px;
    background: var(--midi-indicator);
    border-radius: 50%;
  }

  /* Navigation buttons */
  .setzer-nav, .setzer-bank {
    display: flex;
    gap: 2px;
  }

  .nav-btn {
    font-size: 0.75rem;
    min-width: 32px;
  }

  /* Digital display */
  .setzer-display {
    /* Op een smal extra scherm schuift de balk: het nummer blijft dan staan,
       links van de compacte volumeknop (`right` volgt diens breedte). */
    position: sticky;
    z-index: 1;
    flex-shrink: 0;
    min-width: 52px;
    height: 34px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--setzer-display-bg);
    border: 1px solid var(--setzer-border);
    border-radius: 3px;
    color: var(--setzer-display-fg);
    font-family: 'Courier New', monospace;
    font-size: 1.2rem;
    font-weight: 700;
    letter-spacing: 2px;
    text-shadow: 0 0 6px rgba(232, 160, 32, 0.5);
    padding: 0 0.25rem;
  }

  /* General Cancel button */
  .gc-btn {
    background: var(--setzer-gc-bg);
    border-color: var(--setzer-gc-border);
    color: var(--setzer-gc-text);
    font-weight: 700;
  }

  .gc-btn:hover {
    background: var(--setzer-gc-border);
    color: var(--text-on-primary);
  }

  /* Memory level selector */
  .setzer-memory {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: 0.3rem;
  }
  .memory-label {
    color: var(--setzer-text-muted);
    font-size: 0.65rem;
    font-weight: 700;
    margin-right: 2px;
  }
  .memory-btn {
    min-width: 24px !important;
    height: 28px !important;
    padding: 0 !important;
    font-size: 0.7rem;
  }
  .memory-btn.active {
    background: var(--primary);
    border-color: var(--primary-hover);
    color: var(--text-on-primary);
  }

  /* Crescendo indicator */
  .cresc-indicator {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin-left: 0.6rem;
    padding: 0 0.5rem;
    height: 28px;
    background: var(--setzer-display-bg);
    border: 1px solid var(--setzer-border-strong);
    border-radius: 4px;
    cursor: pointer;
  }
  /* Ingesteld maar uitgeschakeld: gedimd tonen zodat zichtbaar is dat het er is. */
  .cresc-indicator.disabled {
    opacity: 0.45;
  }
  /* Bezig met crescendo-pedaal inleren: pulserende rand. */
  .cresc-indicator.learning {
    border-color: #ff5050;
    box-shadow: 0 0 6px rgba(255, 80, 80, 0.7);
    animation: cresc-learn-pulse 0.8s ease-in-out infinite;
  }
  @keyframes cresc-learn-pulse {
    0%, 100% { box-shadow: 0 0 4px rgba(255, 80, 80, 0.5); }
    50% { box-shadow: 0 0 10px rgba(255, 80, 80, 0.9); }
  }
  .cresc-label {
    color: var(--setzer-cresc-label);
    font-size: 0.7rem;
    font-weight: 700;
    letter-spacing: 0.05em;
  }
  .cresc-leds {
    display: flex;
    gap: 1px;
  }
  .cresc-led {
    width: 6px;
    height: 14px;
    background: var(--setzer-cresc-led-bg);
    border-radius: 1px;
    transition: background 0.05s ease;
  }
  .cresc-led.active {
    background: linear-gradient(to top, var(--setzer-cresc-led-on-start) 0%, var(--setzer-cresc-led-on-end) 100%);
    box-shadow: 0 0 4px rgba(255, 80, 80, 0.6);
  }
  .cresc-value {
    color: var(--setzer-cresc-value);
    font-family: 'Courier New', monospace;
    font-size: 0.72rem;
    font-weight: 700;
    min-width: 32px;
    text-align: right;
  }

  /* Context menu */
  .setzer-context-menu {
    position: fixed;
    z-index: 10000;
    background: var(--menu-bg);
    border: 1px solid var(--menu-border);
    border-radius: 4px;
    box-shadow: 0 4px 12px rgba(0,0,0,0.5);
    overflow: hidden;
  }

  .setzer-context-menu button {
    display: block;
    width: 100%;
    padding: 0.5rem 1rem;
    border: none;
    background: transparent;
    color: var(--menu-text);
    font-size: 0.8rem;
    cursor: pointer;
    text-align: left;
    white-space: nowrap;
  }

  .setzer-context-menu button:hover {
    background: var(--menu-hover-bg);
    color: var(--menu-hover-text);
  }
</style>
