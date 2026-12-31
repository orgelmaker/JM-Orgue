<script>
  // Functies in de opmaak krijgen de toestand die ze lezen als extra argument mee: Svelte ziet anders niet dat het
  // blok opnieuw getekend moet worden (testscripts/check_svelte_afhankelijkheden.mjs bewaakt dit).
  import { leesSetzer, vervangSetzer } from '../lib/setzerOpslag.js';
  import { createEventDispatcher, onMount, onDestroy, tick } from 'svelte';
  import { nogTeDownloaden, teUpdaten, waaromNiet, normPad } from '../lib/aanbod.js';
  import { bestandsNaam, speeltNu, afspeelStappen } from '../lib/midiSpeler.js';
  import { open, confirm } from '@tauri-apps/plugin-dialog';
  import ConsoleBuilder from './ConsoleBuilder.svelte';
  import BasicSettings from './BasicSettings.svelte';
  import CustomCouplers from './CustomCouplers.svelte';
  import OrganBuilder from './OrganBuilder.svelte';
  import ConsoleSurface from './ConsoleSurface.svelte';
  import { BORD_GROEP, bordSleutel, normalizeConsoleLayout, missingConsoleTargets } from '../lib/consoleLayout.js';
  import LayoutSettings from './LayoutSettings.svelte';
  import VoicingPanel from './VoicingPanel.svelte';
  import MidiPlayer from './MidiPlayer.svelte';
  import { t, tx, locale, setLocale, AVAILABLE_LOCALES, LOCALE_LABELS } from '../lib/i18n.js';
  import SetzerBar from './SetzerBar.svelte';
  import EqBanden from './eq/EqBanden.svelte';
  import EqPresetKiezer from './eq/EqPresetKiezer.svelte';
  import { presetBijId, presetNaarBanden } from '../lib/eqPresets.js';
  import { exportParametricEqTxt, exportEigenJson, parseParametricEqTxt } from '../lib/eqImport.js';
  import { luidsprekerBron } from '../lib/eqLuidsprekers.js';
  import { autoPreampDb } from '../lib/eqCurve.js';
  import { loadPanelState, savePanelState } from '../lib/panelState.js';
  import { pasVensterstandToe } from '../lib/vensterStand.js';
  import { registerRegel, korenTekst } from '../lib/registerRegel.js';
  import { volgordeUitOrgelbestand } from '../lib/registerVolgorde.js';
  import { isKoppelSleutel, koppelDivisies, koppelGroep, koppelSleutel, koppelsVanGroep } from '../lib/koppelVolgorde.js';
  import { bewaakOrgelHerstel } from '../lib/legacySettings.js';
  import { midiLearn } from '../lib/midiLearn.js';
  import { midiActionTargets } from '../lib/midiActions.js';
  import { pasSfeerToeAlsGewijzigd } from '../lib/sfeer.js';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, emit } from '@tauri-apps/api/event';

  export let organInfo = null;
  export let loading = false;
  export let loadingProgress = 0;
  export let loadingMessage = '';
  export let showOrganBrowser = true;
  export let simpleMode = false;

  // The portable design belongs to the full organ definition ID. Window/page
  // selection remains local to each screen; drafts never enter autosave.
  let savedConsoleLayout = null;
  let rawConsoleLayout = null;
  let consoleLayoutLoaded = false;
  let consoleLayoutError = '';
  let consoleStorageWarning = '';
  let consoleLayoutKey = '';
  let consoleLayoutRead = 0;
  let consoleLayoutRevision = 0;
  let consolePageId = null;
  let consoleDraftDirty = false;
  let consoleSaving = false;
  let consoleBuilder;
  let organBuilder;
  let organDraftDirty = false;
  let organProjectSaving = false;
  const consoleEventSource = Math.random().toString(36).slice(2);
  $: missingConsoleControls = savedConsoleLayout ? missingConsoleTargets(savedConsoleLayout, organInfo) : [];
  $: customConsoleActive = !!savedConsoleLayout?.enabled && !consoleLayoutError && missingConsoleControls.length === 0;
  // Tremulanten die als knop op de eigen console staan, hoeven niet nog eens los eronder.
  $: placedTremulants = new Set((savedConsoleLayout?.pages || []).flatMap(p => p.elements || []).filter(e => e.kind === 'tremulant').map(e => e.target_id));
  // Het orgel zoals de console het ziet: met de live tremulantstand per divisie.
  $: consoleOrgan = displayOrgan ? { ...displayOrgan, tremulant_label: $t('stops.tremulant'), tremulant_active: tremActive,
    tremulant_extra: Object.keys(tremLfoEnabled || {}).filter(name => tremLfoEnabled[name]) } : displayOrgan;

  async function readConsoleLayout(id, epoch, background = false) {
    const request = ++consoleLayoutRead;
    try {
      const raw = await invoke('get_console_layout', { organId: id });
      if (organInfo?.id !== id || organLoadEpoch !== epoch || request !== consoleLayoutRead) return;
      if (background && (consoleDraftDirty || consoleSaving)) return;
      rawConsoleLayout = raw;
      savedConsoleLayout = normalizeConsoleLayout(raw);
      consoleLayoutError = raw != null && !savedConsoleLayout ? tx('console_builder.load_failed') : '';
      // Een extra venster toont standaard zijn eigen scherm: venster 2 het tweede scherm, enz.
      const page = secondary ? (loadPanelState(id, panelNumber)?.consolePageId ?? savedConsoleLayout?.pages[panelNumber - 1]?.id) : consolePageId;
      consolePageId = savedConsoleLayout?.pages.some(p => p.id === page) ? page : savedConsoleLayout?.pages[0]?.id ?? null;
      consoleLayoutRevision += 1;
    } catch (e) {
      if (organInfo?.id !== id || organLoadEpoch !== epoch || request !== consoleLayoutRead) return;
      consoleLayoutError = `${tx('console_builder.load_failed')} ${String(e)}`;
      savedConsoleLayout = null;
      rawConsoleLayout = null;
    } finally {
      if (organInfo?.id === id && organLoadEpoch === epoch && request === consoleLayoutRead) consoleLayoutLoaded = true;
    }
  }

  $: if (`${organInfo?.id || ''}::${organLoadEpoch}` !== consoleLayoutKey) {
    consoleLayoutKey = `${organInfo?.id || ''}::${organLoadEpoch}`;
    consoleLayoutRead += 1;
    savedConsoleLayout = null;
    rawConsoleLayout = null;
    consoleLayoutLoaded = false;
    consoleLayoutError = '';
    consoleStorageWarning = '';
    consoleDraftDirty = false;
    consoleSaving = false;
    consolePageId = null;
    if (organInfo?.id) readConsoleLayout(organInfo.id, organLoadEpoch);
  }

  function selectConsolePage(e) {
    consolePageId = e.detail.pageId;
    if (secondary) savePanelState(organInfo?.id, panelNumber, { consolePageId });
  }
  async function consoleLayoutSaved(e) {
    if (e.detail.organId !== organInfo?.id) return;
    consoleLayoutRead += 1;
    savedConsoleLayout = normalizeConsoleLayout(e.detail.layout);
    rawConsoleLayout = e.detail.layout;
    consoleLayoutError = '';
    consoleDraftDirty = false;
    if (!savedConsoleLayout?.pages.some(p => p.id === consolePageId)) consolePageId = savedConsoleLayout?.pages[0]?.id ?? null;
    await emit('console-layout-changed', { organId: organInfo.id, source: consoleEventSource });
  }
  async function resetSavedConsoleLayout() {
    const id = organInfo?.id, epoch = organLoadEpoch;
    if (!id || !(await confirm(tx('console_builder.confirm_reset_saved'), { title: tx('console_builder.reset_saved_layout'), kind: 'warning' }))) return;
    if (organInfo?.id !== id || organLoadEpoch !== epoch) return;
    try {
      const result = await invoke('set_console_layout', { organId: id, layout: null });
      if (organInfo?.id !== id || organLoadEpoch !== epoch) return;
      consoleStorageWarning = result?.warning || '';
      await readConsoleLayout(id, epoch);
      await emit('console-layout-changed', { organId: id, source: consoleEventSource });
    } catch (e) {
      if (organInfo?.id === id && organLoadEpoch === epoch) consoleLayoutError = String(e);
    }
  }
  export async function allowModeChange() {
    if (consoleSaving || organProjectSaving) return false;
    if (activeView === 'consolebouwer' && consoleBuilder) return consoleBuilder.allowModeChange();
    if (activeView === 'orgelbouwer' && organBuilder) return organBuilder.allowModeChange();
    return true;
  }

  export async function magConsoleVerlaten() {
    if (organProjectSaving) return false;
    if (organDraftDirty) {
      const discard = await confirm('Niet-opgeslagen wijzigingen in de Orgelbouwer verwerpen?', {
        title: 'Orgelproject bewaren', kind: 'warning', okLabel: 'Verwerpen', cancelLabel: 'Terug',
      });
      if (!discard) return false;
      organBuilder?.resetDraft();
      organDraftDirty = false;
    }
    if (consoleSaving) return false;
    if (!consoleDraftDirty) return true;
    const id = organInfo?.id, epoch = organLoadEpoch;
    const ok = await confirm(tx('console_builder.discard_question'), {
      title: tx('console_builder.discard_title'), kind: 'warning',
      okLabel: tx('console_builder.discard_confirm'), cancelLabel: tx('console_builder.discard_cancel'),
    });
    if (ok && id === organInfo?.id && epoch === organLoadEpoch) {
      consoleBuilder?.resetDraft();
      consoleDraftDirty = false;
    }
    return ok;
  }
  onMount(() => {
    let disposed = false, unlisten;
    listen('console-layout-changed', e => {
      if (e.payload?.source !== consoleEventSource && e.payload?.organId === organInfo?.id && !consoleDraftDirty && !consoleSaving) readConsoleLayout(organInfo.id, organLoadEpoch, true);
    }).then(fn => { if (disposed) fn(); else unlisten = fn; });
    return () => { disposed = true; unlisten?.(); };
  });
  export let midiMappings = [];
  export let midiConnected = false;
  export let sampleRate = 0;
  export let autostartEnabled = false;
  export let restoreRegistration = false;
  // Secundaire modus: deze Console draait in een extra registerscherm
  // (PanelApp). Backend-pushes bij orgelwissel en MIDI-trigger-consumptie
  // blijven dan uit (het hoofdvenster doet die), en divisiekeuze/layout
  // worden per scherm bewaard (panelNumber) i.p.v. in de gedeelde keys.
  export let secondary = false;
  export let panelNumber = null;
  // Secundair + hoofdbalk verborgen: toon in de werkbalk een knop om de balk
  // (Header met tabs/profielwissel/start-stop) weer zichtbaar te maken.
  export let showPanelHeaderToggle = false;
  // Motorsleutel op dit extra scherm tonen (0.9.1): standaard uit op panelen —
  // echte orgels hebben één sleutel — maar altijd aan te zetten via het
  // indelingsmenu, zodat het geluid ook bedienbaar is als het hoofdscherm
  // niet binnen handbereik ligt. Hoofdvenster toont de sleutel altijd.
  export let showMotorKey = false;
  // Speeltafelmodus (0.7.61): App beheert het volledige scherm en geeft hier
  // door of hij aan staat en of de balken tijdelijk zichtbaar zijn.
  export let speeltafelModus = false;
  export let balkenZichtbaar = false;
  let supportedSampleRates = [];

  async function loadSupportedSampleRates() {
    try {
      supportedSampleRates = await invoke('query_supported_sample_rates');
    } catch (e) {
      console.warn('Kon ondersteunde sample rates niet ophalen:', e);
      supportedSampleRates = [];
    }
  }

  // ===== Sampleset silence tools =====
  let samplesetThresholdDb = -60;
  let samplesetPrerollMs = 5;
  let samplesetScan = null;   // ScanReport from backend
  let samplesetTrim = null;   // TrimReport from backend
  let samplesetBusy = false;

  function samplesetDir() {
    return organInfo?.id || '';
  }
  function fmtMs(ms) {
    if (ms == null) return '—';
    return ms >= 1000 ? `${(ms / 1000).toFixed(2)} s` : `${Math.round(ms)} ms`;
  }
  async function scanSampleset() {
    if (!samplesetDir()) return;
    samplesetBusy = true; samplesetTrim = null; samplesetScan = null;
    try {
      samplesetScan = await invoke('scan_sampleset_silence', {
        directory: samplesetDir(), thresholdDb: samplesetThresholdDb,
      });
    } catch (e) { alert(tx('settings.sampleset_error') + ': ' + e); }
    samplesetBusy = false;
  }
  async function trimSampleset() {
    if (!samplesetDir()) return;
    if (!(await confirm(tx('settings.sampleset_confirm')))) return;
    samplesetBusy = true;
    try {
      samplesetTrim = await invoke('trim_sampleset_silence', {
        directory: samplesetDir(), thresholdDb: samplesetThresholdDb, prerollMs: samplesetPrerollMs,
      });
      // Re-scan so the user sees the new state.
      samplesetScan = await invoke('scan_sampleset_silence', {
        directory: samplesetDir(), thresholdDb: samplesetThresholdDb,
      });
    } catch (e) { alert(tx('settings.sampleset_error') + ': ' + e); }
    samplesetBusy = false;
  }

  // ===== Sampleset loop tool =====
  let loopScan = null;     // LoopScanReport
  let loopApply = null;    // LoopApplyReport
  let loopBusy = false;
  let loopOnlyMissing = true;
  async function scanLoops() {
    if (!samplesetDir()) return;
    loopBusy = true; loopApply = null; loopScan = null;
    try {
      loopScan = await invoke('scan_sampleset_loops', { directory: samplesetDir() });
    } catch (e) { alert(tx('settings.sampleset_error') + ': ' + e); }
    loopBusy = false;
  }
  async function applyLoops() {
    if (!samplesetDir()) return;
    if (!(await confirm(tx('sampleset.loops_confirm')))) return;
    loopBusy = true;
    try {
      loopApply = await invoke('apply_sampleset_loops', {
        directory: samplesetDir(), onlyMissing: loopOnlyMissing,
      });
      loopScan = await invoke('scan_sampleset_loops', { directory: samplesetDir() });
    } catch (e) { alert(tx('settings.sampleset_error') + ': ' + e); }
    loopBusy = false;
  }
  export let activeView = 'orgel';
  // Loopt de audio-stream? (uit de status-poll in App; voor de motor-melding)
  export let audioRunning = false;
  export let applyBasicAudioOutput = null;
  export let audioDevices = [];
  export let audioHosts = [];
  export let selectedAudioHost = null;
  export let selectedBufferFrames = null;
  export let midiDevices = [];
  export let selectedAudioDevice = null;
  export let selectedMidiDevice = null;
  // Per-apparaat kanaaltoewijzing (0.9.26): apparaatnaam → kanaal 0-15. Zo
  // bedienen klavieren die fysiek op hetzelfde kanaal zenden toch verschillende
  // werken. Leeg object = alles op standaard (ongewijzigd).
  let deviceChannels = {};
  // Audio-uitvoerprofielen (speakers/hoofdtelefoon) — beheerd in App.svelte.
  export let audioProfiles = { speakers: null, headphones: null, active: null };
  export let audioProfileSwitching = false;
  // Telt op bij elke geslaagde audio-uitgang-herbouw: de per-orgel DSP moet dan
  // opnieuw op de verse audio-thread toegepast worden, ook al is het orgel-id
  // gelijk gebleven (auditbevinding 20).
  export let audioEpoch = 0;
  export let organLoadEpoch = 0;
  // Actuele stream (uit de 100-ms status-poll in App/PanelApp): kanaalaantal,
  // host, apparaat, buffer. Eén bron voor chips, EQ-kanaalkeuze en uitgangspaar
  // — vóór 0.7.37 werd het kanaalaantal één keer bij het aanmaken opgevraagd en
  // nooit ververst, zodat na de (uitgestelde) ASIO-wissel 2 chips bleven staan.
  export let audioChannels = 0;
  export let audioHostActual = '';
  export let audioDeviceActual = '';
  export let audioBufferFrames = 0;
  /// Gevraagde samplerate; null = de standaard van het apparaat.
  export let selectedSampleRate = null;
  // Telt op wanneer een ander venster de kanaalkeuze per klavier wijzigde.
  export let divisionChannelsVersion = 0;
  // Laatst geopende orgel automatisch laden bij het starten (App.svelte).
  export let autoLoadLastOrgan = true;
  // Kruisje op een extra scherm sluit de hele software (App.svelte; standaard
  // uit — een tester verwachtte dat alleen dát venster dichtgaat).
  export let panelCloseQuits = false;

  const dispatch = createEventDispatcher();

  // --- Audio device UX helpers ---------------------------------------------
  // ASIO drivers (bv. ASIO4ALL) leveren maar één apparaat; de keuze van de
  // fysieke uitgang (koptelefoon/luidspreker) gebeurt in het ASIO-paneel, niet
  // hier. Dat detecteren we om een gerichte hint te tonen.
  $: isAsioHost = /asio/i.test(selectedAudioHost || '');

  // Actuele audio-status (host/buffer/samplerate/kanalen) voor de
  // latentie-indicatie in Algemene Instellingen.
  let audioStatus = null;
  async function refreshAudioStatus() {
    try { audioStatus = await invoke('get_status'); } catch (e) { /* polling */ }
  }
  $: audioStatusKey = `${audioHostActual}|${audioDeviceActual}|${audioChannels}|${audioBufferFrames}|${audioEpoch}`;
  $: if (activeView === 'algemene-instellingen' && audioStatusKey) refreshAudioStatus();

  // ===== MIDI-uit terugkoppeling (0.7.9): registerlampen/display op de console =====
  // Protocol + poort + kanaal komen uit localStorage; bij een registratiewijziging
  // stuurt fbSendActive() de actieve id's naar de backend (die diff't en batcht).
  let fbProtocol = localStorage.getItem('jm-orgue-fb-protocol') || 'off';
  let fbPort = localStorage.getItem('jm-orgue-fb-port') || '';
  let fbChannel = Number(localStorage.getItem('jm-orgue-fb-channel')) || 1;      // 1..16
  let fbBaseNote = Number(localStorage.getItem('jm-orgue-fb-basenote')) || 36;   // NoteOnOff auto-toewijzing
  let fbOutputs = [];
  let fbConfigured = false;
  let fbLastSent = null;   // signature van laatst-verstuurde actieve set (dedup)
  let fbBusy = false;

  async function fbRefreshOutputs() {
    try { fbOutputs = await invoke('feedback_list_outputs'); } catch (e) { fbOutputs = []; }
  }
  // Per-register ingeleerde nootnummers (console-tabs volgen zelden een nette
  // reeks). Per orgel bewaard; een ingeleerde noot wint van de auto-toewijzing.
  let fbLearnedNotes = {};   // registerId -> nootnummer
  let fbLearningId = null;   // register dat nú inleert (wacht op consoleknop)
  let fbLearnAll = false;    // sequentiële "alles inleren"-loop actief
  let fbShowLearnList = false;
  function fbLoadLearned() {
    try { fbLearnedNotes = JSON.parse(localStorage.getItem(organUiKey('jm-orgue-fb-notes')) || '{}') || {}; }
    catch (e) { fbLearnedNotes = {}; }
  }
  function fbSaveLearned() {
    try { localStorage.setItem(organUiKey('jm-orgue-fb-notes'), JSON.stringify(fbLearnedNotes)); } catch (e) {}
  }
  // Alle registers + koppels in stabiele volgorde; ingeleerde noot wint van
  // basisnoot + index (zelfde volgorde als fbRegList hieronder).
  function fbBuildSlots() {
    const slots = [];
    let i = 0;
    for (const d of (organInfo?.divisions || [])) {
      for (const s of (d.stops || [])) { slots.push({ id: s.id, note: fbLearnedNotes[s.id] ?? ((fbBaseNote + i) & 0x7F) }); i++; }
    }
    for (const c of (organInfo?.couplers || [])) { slots.push({ id: c.id, note: fbLearnedNotes[c.id] ?? ((fbBaseNote + i) & 0x7F) }); i++; }
    return slots;
  }
  // Lijst voor de inleer-UI. Als $:-statement met expliciete afhankelijkheden —
  // een kale helper-aanroep in de markup zou updates missen (zelfde Svelte-
  // valkuil als de zwel-lampjes, zie 0.7.12).
  $: fbRegList = (() => {
    const list = [];
    let i = 0;
    for (const d of (organInfo?.divisions || [])) {
      for (const s of (d.stops || [])) {
        list.push({ id: s.id, name: `${d.name} — ${s.name}${registerRegel(s, rangsFmt) ? ' ' + registerRegel(s, rangsFmt) : ''}`, auto: (fbBaseNote + i) & 0x7F, learned: fbLearnedNotes[s.id] });
        i++;
      }
    }
    for (const c of (organInfo?.couplers || [])) {
      list.push({ id: c.id, name: $t('feedback.coupler_prefix').replace('{name}', (c.name || '').replace(/\n/g, ' ')), auto: (fbBaseNote + i) & 0x7F, learned: fbLearnedNotes[c.id] });
      i++;
    }
    return list;
  })();
  // Eén register inleren: wacht op de eerstvolgende NoteOn van de console
  // (hergebruikt learn_keyboard_note, 20s timeout). De eerste inleer neemt ook
  // het kanaal van de console over.
  // De MIDI-verwerking wacht tijdens het inleren op één toets; zonder dit seintje hoor je na Annuleren tot 20 s niets.
  function stopToetsWachten() { invoke('cancel_keyboard_note_learn').catch(() => {}); }
  async function fbLearnOne(id) {
    if (fbLearningId) return false;
    if (!midiConnected) { alert(tx('midi.connect_first')); return false; }
    fbLearningId = id;
    try {
      const res = await invoke('learn_keyboard_note');
      if (res) {
        const [ch, note] = res;
        fbLearnedNotes[id] = note;
        fbLearnedNotes = fbLearnedNotes;
        fbChannel = ch + 1; // kanaal van de console overnemen
        fbSaveLearned();
        await fbApplyConfig(true);
        return true;
      }
      return false; // time-out: niets ontvangen
    } catch (e) { return false; }
    finally { fbLearningId = null; }
  }
  // Alles inleren, op volgorde van de lijst; nogmaals klikken stopt. Stopt ook
  // vanzelf bij een time-out (geen knop ingedrukt binnen 20s).
  async function fbLearnAllSeq() {
    if (fbLearnAll) { fbLearnAll = false; stopToetsWachten(); return; }
    fbLearnAll = true;
    for (const r of fbRegList) {
      if (!fbLearnAll) break;
      const ok = await fbLearnOne(r.id);
      if (!ok) break;
    }
    fbLearnAll = false;
  }
  function fbClearLearned() {
    fbLearnedNotes = {};
    fbSaveLearned();
    fbApplyConfig(true);
  }
  function fbActiveIds() {
    const ids = [];
    for (const d of (organInfo?.divisions || [])) for (const s of (d.stops || [])) if (s.drawn) ids.push(s.id);
    for (const c of (organInfo?.couplers || [])) if (c.active) ids.push(c.id);
    return ids;
  }
  // `silent`: de automatische paden (opstart/orgelwissel) mogen geen alert-popup
  // opwerpen wanneer de opgeslagen poort even niet bestaat (console niet
  // aangesloten) — stil degraderen; alleen handmatig "Toepassen" meldt hardop.
  async function fbApplyConfig(silent = false) {
    fbBusy = true;
    localStorage.setItem('jm-orgue-fb-protocol', fbProtocol);
    localStorage.setItem('jm-orgue-fb-port', fbPort);
    localStorage.setItem('jm-orgue-fb-channel', String(fbChannel));
    localStorage.setItem('jm-orgue-fb-basenote', String(fbBaseNote));
    try {
      await invoke('feedback_configure', {
        protocol: fbProtocol,
        port: fbProtocol === 'off' ? null : (fbPort || null),
        channel: Math.max(0, Math.min(15, (Number(fbChannel) || 1) - 1)),
        slots: fbBuildSlots(),
        organName: organInfo?.name || '',
      });
      fbConfigured = fbProtocol !== 'off' && !!fbPort;
      fbLastSent = null;          // forceer een volledige (re)sync
      await fbSendActive();
    } catch (e) {
      fbConfigured = false;
      if (silent === true) console.warn('Terugkoppeling auto-verbinden mislukt:', e);
      else alert(tx('feedback.configure_failed').replace('{error}', String(e)));
    }
    finally { fbBusy = false; }
  }
  async function fbAllOff() {
    try { await invoke('feedback_all_off'); fbLastSent = null; } catch (e) {}
  }
  async function fbSendActive() {
    if (!fbConfigured) return;
    const ids = fbActiveIds();
    const sig = ids.join(',');
    if (sig === fbLastSent) return;
    fbLastSent = sig;
    try { await invoke('feedback_apply', { activeIds: ids }); } catch (e) {}
  }
  // Registratie gewijzigd (toggle/preset/tutti/crescendo/orgel-load) → console
  // meelichten. organInfo wordt door App bij elke wijziging vervangen; de
  // signature-dedup in fbSendActive voorkomt onnodige sends bij ongewijzigde poll.
  // Alleen het HOOFDVENSTER stuurt (niet elk extra scherm — de backend is één
  // gedeelde FeedbackManager; panelen zouden alles dubbel sturen).
  $: if (!secondary && organInfo && fbConfigured) { fbSendActive(); }
  // Auto-verbinden bij opstart én HER-configureren bij orgelwissel: de slot-lijst
  // (register-id's → nootnummers) en de orgelnaam (LCD) horen bij het geladen
  // orgel; zonder resync zou een nieuw orgel geen lampen krijgen totdat de
  // gebruiker handmatig "Toepassen" klikt.
  let fbConfiguredOrganId = null;
  $: if (!secondary && fbProtocol !== 'off' && fbPort && organInfo
        && organInfo.id !== fbConfiguredOrganId) {
    fbConfiguredOrganId = organInfo.id;
    fbLoadLearned();
    fbRefreshOutputs();
    fbApplyConfig(true);
  }
  // Ingeleerde register-noten horen bij het orgel — ook laden wanneer de
  // terugkoppeling (nog) niet actief is, zodat de inleer-lijst klopt.
  let fbNotesOrganId = null;
  $: if (organInfo && organInfo.id !== fbNotesOrganId) {
    fbNotesOrganId = organInfo.id;
    fbLoadLearned();
  }
  // Poortlijst verversen wanneer de Algemene Instellingen open gaan.
  $: if (activeView === 'algemene-instellingen') fbRefreshOutputs();

  // ===== Over & feedback (GitHub) =====
  let appVersion = '';
  let manualUpdateResult = null; // null | 'checking' | 'uptodate' | 'failed' | { version, url }
  // Waar draait deze kopie vandaan? Zie commands::installatie_info: wijst de
  // snelkoppeling naar een andere kopie dan de installatie, dan lijkt het
  // bijwerken te lukken maar staat er de volgende keer weer de oude versie.
  let installatieInfo = null;
  async function loadAppVersion() {
    try {
      const { getVersion } = await import('@tauri-apps/api/app');
      appVersion = await getVersion();
    } catch (e) {}
    try {
      installatieInfo = await invoke('installatie_info');
    } catch (e) {}
  }
  async function openLanguageRequest() {
    try {
      const { githubLanguageRequestUrl } = await import('../lib/github.js');
      await invoke('open_external_url', { url: githubLanguageRequestUrl() });
    } catch (e) { alert(tx('about.feedback_page_failed').replace('{error}', String(e))); }
  }
  async function openFeedbackPage() {
    try {
      const { githubIssuesUrl } = await import('../lib/github.js');
      await invoke('open_external_url', { url: githubIssuesUrl() });
    } catch (e) { alert(tx('about.feedback_page_failed').replace('{error}', String(e))); }
  }

  // Feedback-popup (0.7.23): bericht gaat via een mail-relay (FEEDBACK_ENDPOINT
  // in lib/github.js) rechtstreeks als e-mail naar de maker — zonder dat diens
  // adres in de app staat. Zonder endpoint valt de popup terug op GitHub-issues.
  let fbkOpen = false;
  let fbkMessage = '';
  let fbkEmail = '';
  let fbkIncludeLog = true; // logstaart (huidige + vorige sessie) meesturen
  let fbkStatus = null; // null | 'sending' | 'ok' | 'error' | 'noendpoint'
  async function fbkSubmit() {
    if (!fbkMessage.trim() || fbkStatus === 'sending') return;
    fbkStatus = 'sending';
    try {
      const { FEEDBACK_ENDPOINT } = await import('../lib/github.js');
      if (!FEEDBACK_ENDPOINT) { fbkStatus = 'noendpoint'; return; }
      if (!appVersion) await loadAppVersion();
      // Logstaart alleen ophalen als de gebruiker het vinkje aan laat; fouten
      // (bv. geen logbestand) mogen het versturen niet blokkeren.
      let logTail = null;
      if (fbkIncludeLog) {
        try { logTail = await invoke('get_log_tail', { maxKb: 24 }); } catch (e) { logTail = `(log ophalen mislukt: ${e})`; }
      }
      const res = await fetch(FEEDBACK_ENDPOINT, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
        body: JSON.stringify({
          bericht: fbkMessage,
          afzender: fbkEmail || '(geen afzender opgegeven)',
          versie: appVersion || '?',
          orgel: organInfo?.name || '-',
          ...(logTail != null ? { log: logTail } : {}),
        }),
      });
      fbkStatus = res.ok ? 'ok' : 'error';
      if (res.ok) fbkMessage = '';
    } catch (e) { fbkStatus = 'error'; }
  }
  // Handmatige update-controle. Samen met de controle bij het starten van de
  // app zijn dit de ENIGE twee momenten waarop er gekeken wordt — bewust geen
  // periodieke controle (een melding die tijdens een dienst in beeld ploft).
  // Is de update automatisch te installeren, dan handelt App.svelte dat af
  // (balk met voortgang); hier staat alleen de knop.
  let manualUpdateMac = false;
  async function manualUpdateCheck() {
    manualUpdateResult = 'checking';
    try {
      const { zoekUpdate, autoUpdateOndersteund } = await import('../lib/updater.js');
      if (!appVersion) await loadAppVersion();
      manualUpdateMac = !autoUpdateOndersteund();
      const upd = await zoekUpdate(appVersion);
      manualUpdateResult = upd || 'uptodate';
    } catch (e) {
      // Geen internet, firewall of GitHub-rate-limit: dat is géén "je bent
      // bij". Eigen melding, en de knop blijft actief voor een nieuwe poging.
      console.warn('Handmatige update-controle mislukt:', e);
      manualUpdateResult = 'failed';
    }
  }
  async function openManualUpdate() {
    if (manualUpdateResult && manualUpdateResult.url) {
      try { await invoke('open_external_url', { url: manualUpdateResult.url }); } catch (e) {}
    }
  }
  function startManualUpdate() {
    if (manualUpdateResult && manualUpdateResult.update) dispatch('startUpdate', manualUpdateResult);
  }
  $: if (activeView === 'algemene-instellingen' && !appVersion) loadAppVersion();

  // Geschatte uitgangslatentie: ~2× de bufferduur (dubbele buffering in de
  // driver). 0 frames = driver-default (onbekend, WASAPI ≈ 10 ms per buffer).
  $: audioLatencyMs = (audioStatus && audioStatus.buffer_frames > 0 && audioStatus.sample_rate > 0)
    ? (2 * audioStatus.buffer_frames / audioStatus.sample_rate * 1000)
    : null;

  // Begrijpelijker label voor de host-keuze (waarde blijft de echte cpal-naam).
  // Tweede parameter `_t` wordt in het template als $t meegegeven zodat de
  // keuzelijst bij een taalwissel opnieuw rendert (anders blijft het oude label).
  function prettyHost(name, _t = $t) {
    const n = (name || '').toLowerCase();
    if (/asio/.test(n)) return _t('audio.host_low_latency').replace('{name}', name);
    if (/wasapi/.test(n)) return _t('audio.host_wasapi').replace('{name}', name);
    return name || '—';
  }

  // Raad het type uitgang uit de apparaatnaam zodat we het juiste icoon tonen.
  function deviceKind(name) {
    const n = (name || '').toLowerCase();
    if (/(hoofdtelefoon|koptelefoon|headphone|headset|kopfh|casque|écouteur|ecouteur|earphone)/.test(n)) return 'headphone';
    if (/(luidspreker|speaker|lautsprecher|haut-parleur|haut parleur)/.test(n)) return 'speaker';
    return 'generic';
  }

  // Splits "Hoofdtelefoon (Realtek(R) Audio)" → naam "Hoofdtelefoon", sub "Realtek(R) Audio".
  function deviceLabel(name) {
    const m = (name || '').match(/^(.*?)\s*\(([^)]*(?:\([^)]*\)[^)]*)*)\)\s*$/);
    if (m && m[1].trim()) return m[1].trim();
    return name || '';
  }
  function deviceSub(name) {
    const m = (name || '').match(/^(.*?)\s*\(([^)]*(?:\([^)]*\)[^)]*)*)\)\s*$/);
    return m && m[1].trim() ? m[2].trim() : '';
  }

  // State for MIDI learning
  let learningDivision = null;
  let learningStep = 0;
  let learningTremDivIdx = null; // index van de divisie wiens Tremulant LFO toggle wordt ingeleerd

  // Action codes voor MIDI-learnable knoppen die geen stop/coupler zijn (zie SetzerBar voor 0-23).
  // Tremulant LFO toggle per divisie → 24..39 (max 16 divisies).
  // Algemene toggles: 40 (EQ enable), 41 (Crescendo enable).
  const ACTION_TREM_LFO_BASE = 24;
  const ACTION_EQ_ENABLE = 40;
  const ACTION_CRESCENDO_ENABLE = 41;
  const ACTION_AUDIO_PROFILE = 43; // wissel speakers ↔ hoofdtelefoon
  const ACTION_OUTPUT_EQ = 44;     // uitgangscorrectie (hoofdtelefoon/luidsprekers) aan/uit (0.7.78)
  let tremLfoMidiBindings = {}; // { actionCode: count }
  let globalMidiBindings = {};  // { actionCode: count } voor algemene toggles
  let globalLearningAction = null;

  // Handle MIDI-trigger acties die SetzerBar niet zelf afhandelt
  function handleExternalAction(actionCode) {
    if (actionCode >= ACTION_TREM_LFO_BASE && actionCode < ACTION_TREM_LFO_BASE + 16) {
      const divIdx = actionCode - ACTION_TREM_LFO_BASE;
      const div = displayOrgan?.divisions?.[divIdx];
      if (div) {
        setTremActive(div, !getTremActive(div.name));
      }
    } else if (actionCode === ACTION_EQ_ENABLE) {
      eqEnabled = !eqEnabled;
      updateEq();
    } else if (actionCode === ACTION_CRESCENDO_ENABLE) {
      setCrescendoEnabledUI(!crescendoEnabled);
    } else if (actionCode === ACTION_AUDIO_PROFILE) {
      // Snelle wissel speakers ↔ hoofdtelefoon via MIDI (bv. een piston).
      dispatch('switchAudioProfile', null);
    } else if (actionCode === ACTION_OUTPUT_EQ) {
      // Uitgangscorrectie van het actieve profiel aan/uit; Rust slaat op en
      // past toe, de badge volgt via de status-poll.
      invoke('toggle_output_eq').then(async () => { await laadOutEq(); meldOutEqGewijzigd(); }).catch((e) => console.warn('toggle_output_eq:', e));
    } else if (actionCode === 42) {
      // Computer afsluiten — bubbel naar App.svelte zodat die bevestiging + opslag regelt
      dispatch('shutdownRequest');
    }
  }

  // ===== Consoleknoppen (pistons): zichtbare inleer-lijst (0.7.19) =====
  // Deze acties waren alleen inleerbaar via rechtermuis/3s op de setzerbalk
  // (en "Computer afsluiten" helemaal nergens). Eén vindbare lijst in de
  // Algemene Instellingen; hergebruikt learn_preset_binding/clear_preset_binding.
  // Reactief ($t) zodat de labels de taalkeuze volgen; de markup leest `.name`.
  $: GLOBAL_ACTIONS = [
    { code: 10, name: $t('pistons.set') },
    { code: 11, name: $t('pistons.general_cancel') },
    ...[0, 1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => ({ code: n, name: $t('pistons.digit').replace('{n}', String(n)) })),
    { code: 12, name: $t('pistons.preset_prev') },
    { code: 13, name: $t('pistons.preset_next') },
    { code: 14, name: $t('pistons.preset_minus_10') },
    { code: 15, name: $t('pistons.preset_plus_10') },
    { code: 16, name: $t('pistons.memory_level').replace('{n}', '1') },
    { code: 17, name: $t('pistons.memory_level').replace('{n}', '2') },
    { code: 18, name: $t('pistons.memory_level').replace('{n}', '3') },
    { code: 19, name: $t('pistons.memory_level').replace('{n}', '4') },
    { code: 20, name: $t('pistons.memory_level').replace('{n}', '5') },
    { code: 21, name: $t('pistons.memory_level').replace('{n}', '6') },
    { code: 22, name: $t('pistons.memory_level').replace('{n}', '7') },
    { code: 23, name: $t('pistons.memory_level').replace('{n}', '8') },
    { code: 40, name: $t('pistons.eq_toggle') },
    { code: 41, name: $t('pistons.crescendo_toggle') },
    { code: 42, name: $t('pistons.shutdown') },
    { code: 43, name: $t('pistons.audio_profile') },
    { code: 44, name: $t('pistons.output_eq_toggle') },
  ];
  let showActionLearnList = false;
  $: actionBound = (() => {
    const m = {};
    for (const b of midiBindingsFull) m[b.preset_num] = (m[b.preset_num] || 0) + 1;
    return m;
  })();
  async function clearGlobalAction(actionCode) {
    try {
      await invoke('clear_preset_binding', { presetNum: actionCode });
      await refreshMidiBindingsFull();
    } catch (e) {}
  }

  // Terugmelding in de lijst: de uitslag van het inleren, en welke ingeleerde
  // knop er net is ingedrukt (alleen te zien zolang de setzerbalk niet in beeld is).
  let leerUitslag = null; // { code, gelukt }
  let leerGeannuleerd = false;
  let ingedrukteActie = null;
  let ingedruktTimer = null;
  function annuleerActieLeren() {
    leerGeannuleerd = true;
    invoke('cancel_keyboard_note_learn').catch(() => {});
  }
  onMount(() => {
    let weg = false;
    let stop = null;
    listen('jm-orgue:midi-actie', ({ payload }) => {
      ingedrukteActie = payload;
      clearTimeout(ingedruktTimer);
      ingedruktTimer = setTimeout(() => { ingedrukteActie = null; }, 900);
    }).then((s) => { if (weg) s(); else stop = s; }).catch(() => {});
    return () => { weg = true; stop?.(); clearTimeout(ingedruktTimer); };
  });

  async function learnGlobalAction(actionCode) {
    if ((actionBound[actionCode] || 0) >= 4) { alert(tx('midi.max_signals_alert')); return; }
    globalLearningAction = actionCode;
    leerUitslag = null;
    leerGeannuleerd = false;
    try {
      const geleerd = await invoke('learn_preset_binding', { presetNum: actionCode });
      await refreshMidiBindingsFull();
      if (!leerGeannuleerd) leerUitslag = { code: actionCode, gelukt: !!geleerd };
    } catch (e) {
      console.error('Global MIDI learn failed:', e);
      leerUitslag = { code: actionCode, gelukt: false };
    } finally {
      globalLearningAction = null;
    }
  }

  async function learnTremulantLfo(divIdx) {
    const actionCode = ACTION_TREM_LFO_BASE + divIdx;
    learningTremDivIdx = divIdx;
    try {
      await invoke('learn_preset_binding', { presetNum: actionCode });
      await refreshMidiBindingsFull();
    } catch (e) {
      console.error('Tremulant MIDI learn failed:', e);
    } finally {
      learningTremDivIdx = null;
    }
  }

  // Tel bindings bij organ load — via de centrale structurele lijst, die
  // meteen ook de handmatige koppelingen-editor voedt.
  $: if (organInfo) {
    refreshMidiBindingsFull();
  }

  // Layout state for main view
  let mainLayout = 'horizontal';
  let stopSize = 100; // min-breedte registerknop in px (instelbaar)
  // Hoogte van een registerknop, los van de breedte. Op een klein scherm is de
  // hoogte de schaarse richting, terwijl de breedte nodig blijft om lange
  // registernamen leesbaar te houden. 56 = de oude vaste waarde uit styles.css.
  let stopHeight = 56;
  const STOP_HEIGHT_MIN = 28;
  const STOP_HEIGHT_MAX = 80;
  const STOP_HEIGHT_STAP = 7;
  const geldigeBreedte = (n) => Number.isInteger(n) && n >= 70 && n <= 220;
  const geldigeHoogte = (n) => Number.isInteger(n) && n >= STOP_HEIGHT_MIN && n <= STOP_HEIGHT_MAX;
  // Onder deze hoogte passen naam en voetmaat niet meer onder elkaar; dan
  // zetten we ze naast elkaar (klasse stops-flat).
  const STOP_FLAT_ONDER = 40;
  let knobShape = 'rect'; // 'rect' | 'round' — vorm van de registerknoppen (per orgel)
  // Hoofdbalk + statusbalk van het HOOFDvenster (extra schermen regelen dit
  // zelf via PanelApp/showHeader). Per orgel persistent.
  let showMainChrome = true;

  // MP3-recorder status (poll vanuit backend).
  let recorderStatus = { recording: false, seconds: 0, path: null, frames_dropped: 0, error: null };
  // Formaat van de audio-opname; WAV is 24-bit zonder verlies. Onthouden voor de volgende keer.
  let opnameFormaat = localStorage.getItem('jm-orgue-opname-formaat') === 'wav' ? 'wav' : 'mp3';
  function wisselOpnameFormaat() {
    opnameFormaat = opnameFormaat === 'wav' ? 'mp3' : 'wav';
    localStorage.setItem('jm-orgue-opname-formaat', opnameFormaat);
  }
  let recorderPoll = null;
  function formatSeconds(s) {
    const t = Math.max(0, Math.floor(s));
    const m = Math.floor(t / 60).toString().padStart(2, '0');
    const r = (t % 60).toString().padStart(2, '0');
    return `${m}:${r}`;
  }
  async function pollRecorder() {
    try { recorderStatus = await invoke('get_recording_status'); } catch (e) {}
  }
  async function toggleRecording() {
    try {
      if (recorderStatus.recording) {
        const final = await invoke('stop_recording');
        recorderStatus = final;
        if (final && final.path) {
          const melding = tx('recording.audio_saved').replace('{path}', final.path).replace('{time}', formatSeconds(final.seconds));
          if (await confirm(melding + '\n\n' + tx('recording.open_folder'))) {
            try { await invoke('onthul_bestand', { path: final.path }); } catch (e) { /* map openen mislukt */ }
          }
        }
      } else {
        const path = await invoke('start_recording', { path: null, format: opnameFormaat });
        recorderStatus = { recording: true, seconds: 0, path, frames_dropped: 0, error: null };
      }
    } catch (e) {
      alert(tx('recording.audio_error').replace('{error}', String(e)));
    }
  }

  // MIDI-opname status (poll vanuit backend — live teller events + tijd).
  // Aparte keten van de MP3-opname: dit legt vast wát je speelde (noten/CC), niet de audio.
  let midiRec = { recording: false, event_count: 0, seconds: 0 };
  let midiRecPoll = null;
  let lastMidiPath = null; // MIDI-bestand van de werkbalk-speler: geopend via het menu naast de MIDI-knop, of net opgenomen
  // Menu naast de MIDI-knop en de status van de speler (0.9.56). De speler is dezelfde als die onder Routing; de knop
  // weet zelf welk bestand hij gestart heeft, zodat hij een ander bestand uit die speler niet voor het zijne aanziet.
  let midiMenuOpen = false;
  let midiMenuLinks = false;
  let midiSpeler = { state: 'stopped', position_ms: 0, duration_ms: 0, loaded: false };
  let midiSpelerPoll = null;
  let midiGestartPad = null;
  $: midiSpeeltNu = speeltNu(midiSpeler, midiGestartPad, lastMidiPath);
  $: midiBestandNaam = bestandsNaam(lastMidiPath);

  // Keuzemenu bij het afspelen (externe MIDI-bestanden niet in het juiste bereik): een gedownload bestand gebruikt
  // de kanaalindeling van zijn maker, die zelden klopt met hoe dit orgel is ingeleerd. Hier kiest de gebruiker per
  // kanaal van het bestand een klavier en eventueel een octaaf; dat overschrijft de routering alléén tijdens het
  // afspelen (backend: set_midi_player_routing). Standaard uit = gewoon de console-inleer, net als live spel.
  let midiRouteAan = false;
  let midiKanalen = [];   // [{channel, note_count, low, high}] uit het bestand
  let midiRoutes = [];    // [{channel, division, octave}] de keuze per kanaal
  let midiRoutePad = null; // waarvoor midiKanalen/midiRoutes gelden
  $: midiDivisies = (organInfo?.divisions || []).map(d => ({ naam: d.name, toon: d.display_name || d.name }));

  // Bij een nieuw (of geen) bestand: keuze terugzetten en de routering uitzetten.
  $: if (lastMidiPath !== midiRoutePad) {
    midiRoutePad = lastMidiPath;
    midiRouteAan = false;
    midiKanalen = [];
    midiRoutes = [];
    invoke('set_midi_player_routing', { routes: [] }).catch(() => {});
    if (lastMidiPath) scanMidiKanalen(lastMidiPath);
  }

  async function scanMidiKanalen(pad) {
    try {
      const ks = await invoke('midi_player_scan_channels', { path: pad });
      if (pad !== lastMidiPath) return;
      midiKanalen = ks;
      // Standaardkeuze: kanalen in volgorde → klavieren in volgorde, geen octaafverschuiving.
      midiRoutes = ks.map((k, i) => ({ channel: k.channel, division: midiDivisies[i]?.naam || '', octave: 0 }));
    } catch (e) { midiKanalen = []; midiRoutes = []; }
  }

  async function pasMidiRouteToe() {
    try {
      await invoke('set_midi_player_routing', { routes: midiRouteAan ? midiRoutes : [] });
    } catch (e) {}
  }

  async function zetMidiRouteAan(aan) {
    midiRouteAan = aan;
    if (aan && midiKanalen.length === 0 && lastMidiPath) await scanMidiKanalen(lastMidiPath);
    await pasMidiRouteToe();
  }

  async function pollMidiSpeler() {
    try { midiSpeler = await invoke('midi_player_status'); } catch (e) {}
  }
  function startMidiSpelerPoll() {
    if (!midiSpelerPoll) midiSpelerPoll = setInterval(pollMidiSpeler, 400);
    pollMidiSpeler();
  }
  // Positiebalk: terwijl je sleept toont de balk je eigen positie (midiSleepWaarde), niet de poll;
  // bij loslaten springt de speler naar die plek (midi_seek stuurt intern alles stil, geen hangers).
  let midiSleepWaarde = null;
  $: midiBalkMax = Math.max(1, midiSpeler.duration_ms || 0);
  $: midiBalkWaarde = midiSleepWaarde ?? Math.min(midiSpeler.position_ms || 0, midiBalkMax);
  async function seekMidi(ms) {
    try { await invoke('midi_seek', { positionMs: Math.round(Math.max(0, ms)) }); } catch (e) {}
  }
  function midiBalkInput(e) { midiSleepWaarde = +e.target.value; }
  async function midiBalkChange(e) {
    const doel = +e.target.value;
    midiSleepWaarde = null;
    await seekMidi(doel);
    pollMidiSpeler();
  }

  // MIDI-bestand kiezen en in de werkbalk klaarzetten; afspelen doet de knop die daarna verschijnt.
  async function openMidiBestand() {
    midiMenuOpen = false;
    if (midiRec.recording) return;
    try {
      const gekozen = await open({
        multiple: false,
        title: tx('midi_player.file_dialog_title'),
        filters: [{ name: tx('recording.midi_file_filter'), extensions: ['mid', 'midi', 'smf'] }],
      });
      if (!gekozen) return;
      lastMidiPath = gekozen;
      startMidiSpelerPoll();
    } catch (e) {
      alert(tx('recording.play_failed').replace('{error}', String(e)));
    }
  }

  async function pollMidiRec() {
    try { midiRec = await invoke('midi_recording_status'); } catch (e) {}
  }

  async function toggleMidiRecording() {
    try {
      if (midiRec.recording) {
        // Stoppen → aantal opgenomen events ophalen.
        const count = await invoke('stop_midi_recording');
        if (midiRecPoll) { clearInterval(midiRecPoll); midiRecPoll = null; }
        midiRec = { recording: false, event_count: count, seconds: midiRec.seconds };
        if (!count) {
          await invoke('clear_midi_recording');
          alert(tx('recording.midi_no_notes'));
          return;
        }
        // Opslagdialoog, standaard in Documenten\JM-Orgue-opnames met tijdgestempelde naam.
        const suggested = await invoke('suggest_midi_recording_path');
        const { save } = await import('@tauri-apps/plugin-dialog');
        const path = await save({
          defaultPath: suggested,
          filters: [{ name: tx('recording.midi_file_filter'), extensions: ['mid'] }],
        });
        if (path) {
          await invoke('save_midi_recording', { path });
          lastMidiPath = path;
          startMidiSpelerPoll();
          const melding = tx('recording.midi_saved').replace('{path}', path).replace('{n}', String(count));
          if (await confirm(melding + '\n\n' + tx('recording.open_folder'))) {
            try { await invoke('onthul_bestand', { path }); } catch (e) { /* map openen mislukt */ }
          }
        } else {
          // Geannuleerd → opname verwerpen zodat de status schoon is.
          await invoke('clear_midi_recording');
        }
      } else {
        // Starten — alleen noten (geen registratie); poll voor live teller.
        await invoke('start_midi_recording');
        lastMidiPath = null;
        midiRec = { recording: true, event_count: 0, seconds: 0 };
        if (midiRecPoll) clearInterval(midiRecPoll);
        midiRecPoll = setInterval(pollMidiRec, 300);
      }
    } catch (e) {
      alert(tx('recording.midi_error').replace('{error}', String(e)));
    }
  }

  // Het MIDI-bestand van de werkbalk afspelen, of stoppen als het speelt (of verder na een pauze onder Routing).
  // Let op: trek zelf de registers, anders blijft het orgel stil (een bestand bevat alleen noten).
  async function playLastMidi() {
    if (!lastMidiPath) return;
    try {
      await pollMidiSpeler();
      // De stappen komen uit lib/midiSpeler.js (met tests). Speelt er iets anders (bijvoorbeeld een bestand uit de
      // speler onder Routing), dan staat daar eerst een 'stop' voor.
      for (const stap of afspeelStappen(midiSpeler, midiGestartPad, lastMidiPath)) {
        if (stap === 'stop') await invoke('midi_stop_playback');
        else if (stap === 'hervat') await invoke('midi_resume_playback');
        else if (stap === 'speel') {
          await invoke('midi_play_file', { path: lastMidiPath });
          midiGestartPad = lastMidiPath;
        }
      }
      await pollMidiSpeler();
    } catch (e) {
      alert(tx('recording.play_failed').replace('{error}', String(e)));
    }
  }

  // ---- Automatisch MIDI-archief (0.7.38) ----
  // Achtergrond-recorder in de backend (midi_archive.rs): start bij de eerste
  // noot, stopt na stilte, schrijft .mid in de archiefmap. Hier alleen de
  // instellingen, de live status en de lijst met de nieuwste bestanden.
  let archiveCfg = { enabled: false, dir: '', dir_is_default: true, silence_secs: 20, min_notes: 4, min_secs: 5 };
  let archiveStatus = { enabled: false, archiving: false, event_count: 0, seconds: 0, files_written: 0, last_file: null, last_error: null };
  let archiveFiles = [];
  let archiveFilesStamp = -1;
  let archivePoll = null;

  async function loadArchiveConfig() {
    try { archiveCfg = await invoke('get_midi_archive_config'); } catch (e) {}
  }
  async function saveArchiveConfig() {
    try {
      archiveCfg = await invoke('set_midi_archive_config', { config: {
        enabled: !!archiveCfg.enabled,
        // Standaardmap niet als eigen keuze vastleggen: leeg = standaard.
        dir: archiveCfg.dir_is_default ? '' : (archiveCfg.dir || ''),
        dir_is_default: !!archiveCfg.dir_is_default,
        silence_secs: Number(archiveCfg.silence_secs) || 0,
        min_notes: Number(archiveCfg.min_notes) || 0,
        min_secs: Number(archiveCfg.min_secs) || 0,
      } });
      await refreshArchiveList();
    } catch (e) {
      alert(tx('midi_archive.error').replace('{error}', String(e)));
      await loadArchiveConfig();
    }
  }
  async function refreshArchiveList() {
    try { archiveFiles = await invoke('midi_archive_list'); } catch (e) { archiveFiles = []; }
  }
  async function pollArchive() {
    try {
      const s = await invoke('midi_archive_status');
      archiveStatus = s;
      if (s.files_written !== archiveFilesStamp) {
        archiveFilesStamp = s.files_written;
        await refreshArchiveList();
      }
    } catch (e) {}
  }
  async function chooseArchiveDir() {
    try {
      const d = await open({ directory: true, multiple: false, defaultPath: archiveCfg.dir || undefined });
      if (d) {
        archiveCfg.dir = d;
        archiveCfg.dir_is_default = false;
        await saveArchiveConfig();
      }
    } catch (e) {
      alert(tx('midi_archive.error').replace('{error}', String(e)));
    }
  }
  async function resetArchiveDir() {
    archiveCfg.dir = '';
    archiveCfg.dir_is_default = true;
    await saveArchiveConfig();
  }
  async function openArchiveDir() {
    try { await invoke('midi_archive_open_dir'); }
    catch (e) { alert(tx('midi_archive.error').replace('{error}', String(e))); }
  }
  // Bestaande speler; MidiPlayer.svelte toont de voortgang. Net als bij
  // playLastMidi: registers zelf trekken (archief = alleen noten).
  async function playArchiveFile(f) {
    try { await invoke('midi_play_file', { path: f.path }); }
    catch (e) { alert(tx('recording.play_failed').replace('{error}', String(e))); }
  }
  async function deleteArchiveFile(f) {
    if (!(await window.confirm(tx('midi_archive.delete_confirm').replace('{name}', f.name)))) return;
    try {
      await invoke('midi_archive_delete', { path: f.path });
      await refreshArchiveList();
    } catch (e) {
      alert(tx('midi_archive.error').replace('{error}', String(e)));
    }
  }
  function fmtEpoch(e) {
    try { return new Date(e * 1000).toLocaleString(); } catch (err) { return ''; }
  }
  // Status/lijst alleen pollen zolang de Algemene Instellingen zichtbaar zijn
  // (zelfde patroon als de BLE-teller); elders is het blok onzichtbaar.
  $: {
    if (activeView === 'algemene-instellingen' && !archivePoll) {
      loadArchiveConfig();
      refreshArchiveList();
      pollArchive();
      archivePoll = setInterval(pollArchive, 500);
    } else if (activeView !== 'algemene-instellingen' && archivePoll) {
      clearInterval(archivePoll);
      archivePoll = null;
    }
  }

  // ---- Noteren: MIDI-opname als notenschrift in het notatievenster ----
  // Opent een eigen venster (#notation) dat de opname via de backend naar
  // MusicXML omzet en met OpenSheetMusicDisplay rendert (afdrukken/PDF/
  // MusicXML-opslag gebeurt dáár). Zonder recente opname: bestandskeuze.
  // Open het notatievenster in live-modus (verse Score) — geen bestand nodig.
  // Achter de rode opname-knop in het venster start capture_notation_event.
  async function openLiveNotation() {
    try {
      const { WebviewWindow } = await import('@tauri-apps/api/webviewWindow');
      const label = `notation-${Date.now()}`;
      const webview = new WebviewWindow(label, {
        url: `index.html#notation&live=1`,
        title: tx('notation.live_window_title'),
        width: 1100, height: 800, center: true, resizable: true,
      });
      webview.once('tauri://error', (e) => {
        console.error('Live-notatievenster openen mislukt:', e);
        alert(tx('notation.open_failed'));
      });
    } catch (e) {
      alert(tx('notation.open_failed_error').replace('{error}', String(e)));
    }
  }

  // (Oude file-modus openers verwijderd — één ingang naar notatie: het
  // live-notatievenster. Binnen het venster kies je via "Openen…" een
  // bestaand MIDI-bestand dat als import-take aan de score wordt toegevoegd.)
  let selectedDivisions = [];
  let openPanels = [];

  // Volume / Reverb / Tuning
  let volume = -6;
  let reverb = 30;
  import { temperaments as alleStemmingen } from '../temperaments.js';
  // Eigen variabele: aan een geïmporteerde lijst ziet Svelte een toevoeging niet, en dan mist de keuzelijst haar.
  let temperaments = alleStemmingen;
  let selectedTemperament = 0; // index into temperaments array (0 = Origineel (zoals opgenomen), 1 = gelijkzwevend)
  let showCustomTemperament = false;
  let customCents = [0,0,0,0,0,0,0,0,0,0,0,0];
  const noteNames = ['C','C#','D','D#','E','F','F#','G','G#','A','A#','B'];

  // Load custom temperaments from localStorage
  try {
    const saved = localStorage.getItem('jm-orgue-custom-temperaments');
    if (saved) {
      const customs = JSON.parse(saved);
      for (const ct of customs) {
        temperaments.push(ct);
      }
    }
  } catch (e) {}
  // Scala-stemmingen (.scl) uit vorige sessies terugplaatsen (0.9.14).
  try {
    const scalas = JSON.parse(localStorage.getItem('jm-orgue-scala-temperaments') || '[]');
    for (const s of scalas) temperaments.push(s);
  } catch (e) {}

  function saveCustomTemperament() {
    const name = prompt(tx('temperaments.name_prompt'));
    if (!name) return;
    const custom = {
      name, nameDutch: name, category: 'custom', period: 'Eigen', year: 2026,
      modernUse: true, description: 'Eigen stemming',
      cents: [...customCents],
    };
    temperaments.push(custom);
    temperaments = temperaments;
    selectedTemperament = temperaments.length - 1;
    // Save customs to localStorage
    const customs = temperaments.filter(t => t.category === 'custom');
    localStorage.setItem('jm-orgue-custom-temperaments', JSON.stringify(customs));
    onTemperamentChange();
    showCustomTemperament = false;
  }

  // Scala-bestand (.scl) inlezen en als eigen stemming toevoegen (0.9.14).
  // Standaard microtoon-/historische-stemmingen-formaat van Huygens-Fokker;
  // elke moderne stem-toepassing exporteert ze zo. We ondersteunen alleen
  // 12 toonhoogten per octaaf en zetten de A-noot als referentie, net als
  // de bestaande tabellen.
  async function laadScalaStemming() {
    try {
      const inp = document.createElement('input');
      inp.type = 'file';
      inp.accept = '.scl,text/plain,text/x-scala';
      inp.style.display = 'none';
      document.body.appendChild(inp);
      const kiezen = new Promise((r) => { inp.addEventListener('change', () => r(inp.files?.[0] ?? null), { once: true }); });
      inp.click();
      const bestand = await kiezen;
      inp.remove();
      if (!bestand) return;
      const bron = await bestand.text();
      const { parseScala } = await import('../lib/scala.js');
      const gelezen = parseScala(bron, bestand.name.replace(/\.scl$/i, ''));
      const naam = gelezen.name || bestand.name.replace(/\.scl$/i, '');
      // Dubbel toevoegen voorkomen: dezelfde naam vervangt het eerdere item.
      const bestaand = temperaments.findIndex((t) => t.category === 'scala' && t.name === naam);
      const nieuw = {
        name: naam, nameDutch: naam, category: 'scala',
        period: 'Scala-bestand (.scl)', year: null, modernUse: true,
        description: `Ingelezen uit ${bestand.name}. Scala-stemming (Huygens-Fokker-formaat).`,
        cents: gelezen.cents,
      };
      if (bestaand >= 0) {
        temperaments[bestaand] = nieuw;
        selectedTemperament = bestaand;
      } else {
        temperaments.push(nieuw);
        selectedTemperament = temperaments.length - 1;
      }
      temperaments = temperaments;
      const scalas = temperaments.filter((t) => t.category === 'scala');
      localStorage.setItem('jm-orgue-scala-temperaments', JSON.stringify(scalas));
      await onTemperamentChange();
    } catch (e) {
      console.error('Scala laden mislukt:', e);
      alert((tx('temperaments.scala_load_failed') || 'Scala-bestand laden mislukt') + ':\n' + (e?.message || e));
    }
  }

  function applyCustomCents() {
    const name = temperaments[selectedTemperament]?.name || 'Aangepast';
    // Eigen cents = een echte stemming → hertemperen (zoals GrandOrgue).
    invoke('set_temperament', { noteOffsets: customCents, fineTune, name, retune: true }).catch(console.error);
    meldKlank();
  }
  let fineTune = 0; // cents offset from A440

  // ---- Galm, stemming en toonhoogte: meteen bewaren en in elk venster gelijk ----
  // Elk venster houdt deze waarden zelf bij. Zonder dit seintje toonde een ander venster de oude keuze, en schreef
  // het die bij de eerste eigen wijziging weer terug.
  let klankTimer = null;
  let unlistenKlank = null;
  function meldKlank() {
    clearTimeout(klankTimer);
    const organ = organInfo?.id;
    klankTimer = setTimeout(() => {
      klankTimer = null;
      if (!organ || organInfo?.id !== organ) return;
      dispatch('refreshMidiMappings'); // autosave in App
      emit('jm-orgue:klank-gewijzigd', {
        bron: eigenVensterLabel, organ,
        galm: { reverbType, reverbPreset, reverbRt60, reverbPreDelay, reverbDamping, reverbRoomSize, reverb, reverbIrPath, reverbIrLoaded, reverbIrName },
        stemming: temperaments[selectedTemperament], customCents, fineTune, pitchOffsetCents,
      }).catch(() => {});
    }, 250);
  }
  // Alleen de stand tonen: de backend heeft hem al, opnieuw sturen zou de galmstaart wissen.
  function neemKlankOver(p) {
    if (!p || p.bron === eigenVensterLabel || p.organ !== organInfo?.id || klankTimer) return;
    lastReverbAppliedKey = `${organInfo.name}|${p.galm.reverbType}`;
    ({ reverbType, reverbPreset, reverbRt60, reverbPreDelay, reverbDamping, reverbRoomSize, reverb, reverbIrPath, reverbIrLoaded, reverbIrName } = p.galm);
    if (p.stemming) {
      const i = temperaments.findIndex(t => t.name === p.stemming.name && t.category === p.stemming.category);
      if (i >= 0) { temperaments[i] = p.stemming; selectedTemperament = i; }
      else { temperaments.push(p.stemming); selectedTemperament = temperaments.length - 1; }
      temperaments = temperaments;
    }
    customCents = [...p.customCents];
    fineTune = p.fineTune;
    pitchOffsetCents = p.pitchOffsetCents;
  }
  // Crescendo state
  let crescendoEnabled = false;
  let crescendoStages = [];
  let crescendoStage = 0;
  let crescendoNumStages = 15;
  let crescendoLearning = false;
  let crescendoBinding = null;
  // Na een lokale matrix-bewerking de backend-poll even niet laten terugschrijven
  // (de push is nog onderweg; een oud poll-antwoord zou de bewerking wissen).
  let crescDirtyUntil = 0;

  function getAllStopIds() {
    if (!displayOrgan) return [];
    return displayOrgan.divisions.flatMap(d => d.stops.map(s => s.id));
  }

  // ---- Crescendo automatisch vullen (0.7.67) ----
  // Het voorstel komt uit de backend (crescendo_voorstel.rs): van de zachtste
  // 8' per manuaal en een zachte 16' in het pedaal, via principalen, 2' en
  // mengwerken naar de tongwerken, met koppels op een vaste plek en zonder
  // tremulanten, zwevingen en effectregisters. Onafhankelijk van hoe de
  // registers op het scherm gesorteerd zijn.
  const CRESC_OPTIES_STANDAARD = { koppels: true, octaafkoppels: false, kleur: true, tutti_extra: true };
  let crescOpties = { ...CRESC_OPTIES_STANDAARD };
  // De matrix van vóór de laatste Auto-fill, voor "Ongedaan maken" (alleen
  // in het geheugen van dit venster).
  let crescVorige = null;

  function leesCrescOpties() {
    try {
      const opgeslagen = JSON.parse(readOrganUiPref('jm-orgue-cresc-opties') || 'null');
      crescOpties = { ...CRESC_OPTIES_STANDAARD, ...(opgeslagen && typeof opgeslagen === 'object' ? opgeslagen : {}) };
    } catch (e) {
      crescOpties = { ...CRESC_OPTIES_STANDAARD };
    }
  }
  function zetCrescOptie(naam, aan) {
    crescOpties = { ...crescOpties, [naam]: aan };
    try { localStorage.setItem(organUiKey('jm-orgue-cresc-opties'), JSON.stringify(crescOpties)); } catch (e) {}
  }

  async function autoFillCrescendo() {
    if (!displayOrgan) return;
    // Eigen werk niet ongevraagd wegvegen. window.confirm is in Tauri een
    // Promise (dialoog-plugin), dus await.
    const heeftInhoud = crescendoStages.some(trap => Array.isArray(trap) && trap.length > 0);
    if (heeftInhoud && !(await window.confirm($t('crescendo.autofill_confirm')))) return;
    try {
      const voorstel = await invoke('crescendo_voorstel', { numStages: crescendoNumStages, opties: crescOpties });
      if (!Array.isArray(voorstel)) return;
      crescVorige = crescendoStages.map(trap => Array.isArray(trap) ? [...trap] : []);
      crescendoStages = voorstel;
      saveCrescendo();
    } catch (e) {
      console.error('Crescendovoorstel mislukt:', e);
    }
  }

  function crescOngedaan() {
    if (!crescVorige) return;
    crescendoStages = crescVorige;
    crescVorige = null;
    saveCrescendo();
  }

  // Crescendo van de set (E4): de trappen die een leesbare set zelf meebrengt, als extra
  // voorstel naast Auto-fill. Alleen registers (koppels en tremulanten van de set worden niet
  // overgenomen). Niets verandert zonder dat je erom vraagt; Ongedaan maken werkt ook hier.
  let setCrescendoInfo = null;
  async function haalSetCrescendo() {
    try { setCrescendoInfo = await invoke('get_set_crescendo'); } catch (e) { setCrescendoInfo = null; }
  }
  async function autoFillCrescendoVanSet() {
    if (!displayOrgan) return;
    const heeftInhoud = crescendoStages.some(trap => Array.isArray(trap) && trap.length > 0);
    if (heeftInhoud && !(await window.confirm($t('crescendo.autofill_confirm')))) return;
    try {
      const voorstel = await invoke('set_crescendo_voorstel', { numStages: crescendoNumStages });
      if (!Array.isArray(voorstel)) return;
      crescVorige = crescendoStages.map(trap => Array.isArray(trap) ? [...trap] : []);
      crescendoStages = voorstel;
      saveCrescendo();
    } catch (e) {
      console.error('Crescendo van de set mislukt:', e);
    }
  }

  // Crescendo wordt PER ORGEL bewaard — sinds 0.7.38 in de backend (OrganSettings,
  // .jm-settings.json), niet meer in localStorage. De oude per-orgel-sleutel
  // (hash van het orgel-id) wordt eenmalig gemigreerd en daarna verwijderd.
  function hashCode(str) {
    let h = 0;
    for (let i = 0; i < (str || '').length; i++) { h = ((h << 5) - h) + str.charCodeAt(i); h |= 0; }
    return Math.abs(h).toString(36);
  }
  function crescKey() {
    return organInfo && organInfo.id ? 'jm-orgue-crescendo-' + hashCode(organInfo.id) : 'jm-orgue-crescendo';
  }
  // Per-orgel localStorage-sleutel voor pure UI-voorkeuren (zwel/koppel-zichtbaarheid,
  // layout, knopgrootte). Zo lekken ze niet meer tussen orgels.
  function organUiKey(base) {
    return organInfo && organInfo.id ? base + '-' + hashCode(organInfo.id) : base;
  }
  // Lees een per-orgel UI-key; valt eenmalig terug op de oude globale key (migratie).
  function readOrganUiPref(base) {
    const v = localStorage.getItem(organUiKey(base));
    if (v !== null) return v;
    return localStorage.getItem(base); // legacy globale waarde (migratie naar dit orgel)
  }

  // Matrix/aantal stappen naar de backend (bron van waarheid; past de huidige
  // trap direct opnieuw toe) en de per-orgel opslag laten bijwerken.
  async function saveCrescendo() {
    crescDirtyUntil = Date.now() + 1500;
    try {
      await invoke('set_crescendo_config', { stages: crescendoStages, enabled: crescendoEnabled, numStages: crescendoNumStages });
      dispatch('refreshOrgan');
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Failed to save crescendo:', e);
    }
  }

  // Alleen aan/uit (checkbox, piston 41): stuurt de (mogelijk verouderde) matrix
  // van dit venster NIET mee. Uit → backend trekt de trede-registers weg.
  async function setCrescendoEnabledUI(enabled) {
    crescendoEnabled = enabled;
    crescDirtyUntil = Date.now() + 1500;
    try {
      await invoke('set_crescendo_enabled', { enabled });
      dispatch('refreshOrgan');
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Failed to toggle crescendo:', e);
    }
  }

  // Backend-config → UI-state, met JSON-guard (geen re-render bij gelijke inhoud).
  function applyCrescendoConfig(cfg) {
    if (!cfg || typeof cfg !== 'object') return;
    const stages = Array.isArray(cfg.stages) ? cfg.stages : [];
    if (JSON.stringify(stages) !== JSON.stringify(crescendoStages)) crescendoStages = stages;
    if (!!cfg.enabled !== crescendoEnabled) crescendoEnabled = !!cfg.enabled;
    const n = cfg.num_stages > 0 ? cfg.num_stages : 15;
    if (n !== crescendoNumStages) crescendoNumStages = n;
    if (typeof cfg.stage === 'number' && cfg.stage !== crescendoStage) crescendoStage = cfg.stage;
    // Pedaalbinding (elders ingeleerd/gewijzigd) meenemen, met JSON-guard.
    const b = Array.isArray(cfg.binding) && cfg.binding.length === 5
      ? { channel: cfg.binding[0], cc: cfg.binding[1], min: cfg.binding[2], max: cfg.binding[3], invert: !!cfg.binding[4] }
      : null;
    if (JSON.stringify(b) !== JSON.stringify(crescendoBinding)) crescendoBinding = b;
  }

  // Laad de crescendo-config voor het huidige orgel uit de backend. Staat daar
  // nog niets (orgel van vóór 0.7.38), dan eenmalig de oude localStorage-config
  // migreren (alleen het hoofdvenster pusht) en de oude sleutels verwijderen.
  async function loadCrescendoForOrgan(isCurrent = () => true) {
    let cfg = null;
    try { cfg = await invoke('get_crescendo_config'); } catch (e) { cfg = null; }
    if (!isCurrent()) return;
    const backendLeeg = !cfg || (!Array.isArray(cfg.stages) || cfg.stages.length === 0) && !cfg.enabled;
    if (backendLeeg && !secondary) {
      let legacy = null;
      try {
        const saved = localStorage.getItem(crescKey()) || localStorage.getItem('jm-orgue-crescendo');
        if (saved) legacy = JSON.parse(saved);
      } catch (e) { legacy = null; }
      let gepusht = false;
      if (legacy && Array.isArray(legacy.stages) && legacy.stages.length) {
        // Alleen IDs die in dít orgel bestaan (de globale sleutel kon van een ander orgel zijn).
        const known = new Set([...getAllStopIds(), ...((organInfo?.couplers || []).map(c => c.id))]);
        const stages = legacy.stages.map(s => (Array.isArray(s) ? s.filter(id => known.has(id)) : []));
        if (stages.some(s => s.length)) {
          crescendoStages = stages;
          crescendoEnabled = legacy.enabled || false;
          crescendoNumStages = legacy.numStages || 15;
          try {
            await invoke('set_crescendo_config', { stages: crescendoStages, enabled: crescendoEnabled, numStages: crescendoNumStages });
            if (!isCurrent()) return;
            dispatch('refreshMidiMappings');
            gepusht = true;
          } catch (e) { console.error('Crescendo-migratie mislukt:', e); }
        }
      }
      try { localStorage.removeItem(crescKey()); localStorage.removeItem('jm-orgue-crescendo'); } catch (e) {}
      if (!gepusht) { crescendoStages = []; crescendoEnabled = false; crescendoNumStages = 15; }
    } else if (cfg) {
      applyCrescendoConfig(cfg);
    } else {
      crescendoStages = [];
    }
    crescendoStage = 0;
    loadCrescendoBinding();
  }

  // Backend-config volgen (andere vensters/piston/pedaal): elke seconde vanuit
  // refreshSharedPrefs, met guard tegen terugschrijven van een lopende bewerking.
  async function pollCrescendoConfig() {
    if (Date.now() < crescDirtyUntil) return;
    try {
      const cfg = await invoke('get_crescendo_config');
      if (Date.now() < crescDirtyUntil) return;
      applyCrescendoConfig(cfg);
    } catch (e) {}
  }

  // ---- Crescendo-editor (matrix: rijen = registers, kolommen = stappen) ----
  // Zorg dat crescendoStages exact `crescendoNumStages` stappen heeft.
  function ensureCrescStages() {
    const arr = Array.isArray(crescendoStages) ? crescendoStages.map(s => Array.isArray(s) ? s.slice() : []) : [];
    while (arr.length < crescendoNumStages) arr.push([]);
    arr.length = crescendoNumStages;
    return arr;
  }
  function isStopInStage(stepIdx, stopId) {
    return Array.isArray(crescendoStages[stepIdx]) && crescendoStages[stepIdx].includes(stopId);
  }
  // Zet één cel (stap × register) aan/uit.
  function toggleCrescCell(stepIdx, stopId) {
    const arr = ensureCrescStages();
    const set = new Set(arr[stepIdx]);
    if (set.has(stopId)) set.delete(stopId); else set.add(stopId);
    arr[stepIdx] = Array.from(set);
    crescendoStages = arr;
    saveCrescendo();
  }
  // Vul een register cumulatief: aan vanaf deze stap t/m het einde (klassiek crescendo-gedrag).
  function fillStopFrom(stepIdx, stopId) {
    const arr = ensureCrescStages();
    const turnOn = !isStopInStage(stepIdx, stopId); // toggle-richting o.b.v. de aangeklikte stap
    for (let i = 0; i < arr.length; i++) {
      const set = new Set(arr[i]);
      if (i >= stepIdx && turnOn) set.add(stopId);
      else if (i >= stepIdx && !turnOn) set.delete(stopId);
      arr[i] = Array.from(set);
    }
    crescendoStages = arr;
    saveCrescendo();
  }
  function clearCrescendo() {
    crescendoStages = Array.from({ length: crescendoNumStages }, () => []);
    saveCrescendo();
  }
  // Aantal stappen wijzigen: bij krimp met gevulde hogere stappen eerst bevestigen
  // (die stappen gaan verloren); de backend clampt de huidige trap.
  async function setCrescendoNumStagesUI(n) {
    const oud = crescendoNumStages;
    const verlies = n < oud && (crescendoStages || []).slice(n).some(s => Array.isArray(s) && s.length);
    // LET OP: {new} staat twee keer in de tekst (in alle talen), dus met /g
    // vervangen — een gewone .replace() pakt alleen het eerste voorkomen en
    // laat letterlijk "{new}" in de bevestigingsvraag staan.
    if (verlies && !(await confirm(tx('crescendo.shrink_confirm').replace(/\{old\}/g, String(oud)).replace(/\{new\}/g, String(n))))) {
      crescendoNumStages = oud; // select terugzetten
      return;
    }
    crescendoNumStages = n;
    crescendoStages = ensureCrescStages();
    if (crescendoStage > n) crescendoStage = n;
    saveCrescendo();
  }

  // Trap zetten (klik op de balk/kolomkop): de backend past hem additief toe
  // (zelfde kern als het pedaal); daarna alleen get_organ_info verversen.
  async function setCrescendoStage(stage) {
    try {
      await invoke('set_crescendo_stage', { stage });
      crescendoStage = stage;
      dispatch('refreshOrgan');
    } catch (e) {
      console.error('Failed to set crescendo stage:', e);
    }
  }

  async function learnCrescendoPedal() {
    await learnPedalFlow('crescendo');
  }

  async function toggleCrescendoInvert(invert) {
    try {
      await invoke('set_crescendo_invert', { invert });
      await loadCrescendoBinding();
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Failed to toggle crescendo invert:', e);
    }
  }

  async function setCrescendoRangeUI(minVal, maxVal) {
    const mn = Math.max(0, Math.min(127, minVal | 0));
    const mx = Math.max(0, Math.min(127, maxVal | 0));
    if (Math.abs(mx - mn) < 8) {
      alert(tx('learn.pedal_range_too_small'));
      await loadCrescendoBinding();
      return;
    }
    try {
      await invoke('set_crescendo_range', { minVal: mn, maxVal: mx });
      await loadCrescendoBinding();
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Failed to set crescendo range:', e);
    }
  }

  // Crescendo-binding (incl. min/max/invert) uit de backend — bij orgel-load en
  // na elke binding-mutatie expliciet, niet via een reactive op organInfo.
  async function loadCrescendoBinding() {
    try {
      const r = await invoke('get_crescendo_binding');
      if (Array.isArray(r) && r.length === 5) {
        crescendoBinding = { channel: r[0], cc: r[1], min: r[2], max: r[3], invert: !!r[4] };
      } else {
        crescendoBinding = null;
      }
    } catch (e) {}
  }

  // EQ: vrije banden (GrandOrgue-stijl) — per band type, frequentie, gain,
  // bandbreedte (octaven) en doelkanaal (null = alle uitgangskanalen).
  let eqEnabled = false;
  const defaultEqBands = () => ([
    { enabled: true, band_type: 'lowshelf', freq: 200, gain_db: 0, bandwidth: 1.0, q: null, channel: null },
    { enabled: true, band_type: 'peak', freq: 1000, gain_db: 0, bandwidth: 2.0, q: null, channel: null },
    { enabled: true, band_type: 'highshelf', freq: 4000, gain_db: 0, bandwidth: 1.0, q: null, channel: null },
  ]);
  let eqBands = defaultEqBands();
  // Voorversterking (0.7.76): Auto = −(grootste opgetelde versterking), zodat
  // een opgehaald laag niet in de begrenzer loopt; de backend geeft de
  // effectieve waarde terug. Oude orgelinstellingen laden met Auto uit en
  // 0 dB en klinken dus onveranderd.
  let eqPreampDb = 0;
  let eqPreampAuto = true;
  let eqPreampEffectief = 0;
  // Auto-waarde (−grootste versterking) van de huidige banden, ook in handmatige
  // stand: daartegen wordt de hand-instelling gewaarschuwd.
  let eqPreampAutoWaarde = 0;
  // Sterkte 0–100 % (0.7.80): schaalt de banden vóór het sturen; de preset blijft.
  let eqStrength = 100;
  // Eenheid van de steilheid: 'oct' (bandbreedte in octaven) of 'q' (AutoEq).
  let eqBwUnit = 'oct';
  try { if (localStorage.getItem('jm-orgue-eq-bw-unit') === 'q') eqBwUnit = 'q'; } catch (e) {}
  function setEqBwUnit(u) { eqBwUnit = u === 'q' ? 'q' : 'oct'; try { localStorage.setItem('jm-orgue-eq-bw-unit', eqBwUnit); } catch (e) {} }
  // Q ↔ bandbreedte (analoge RBJ-benadering; identiek aan vpo_audio::q_naar_bandbreedte).
  // De bandbewerking zelf zit sinds 0.7.77 in eq/EqBanden.svelte.
  const qToBw = (q) => (2 / Math.LN2) * Math.asinh(1 / (2 * Math.max(0.05, q)));

  // EQ wordt per orgel opgeslagen in de backend (.jm-settings.json) en bij load geladen
  // via loadAudioSettingsForOrgan() — niet meer in een globale localStorage-key.

  async function updateEq() {
    try {
      const res = await invoke('set_eq_bands', {
        enabled: eqEnabled,
        bands: eqBands.map(b => ({
          enabled: !!b.enabled,
          band_type: b.band_type,
          freq: Number(b.freq) || 1000,
          gain_db: Number(b.gain_db) || 0,
          bandwidth: Number(b.bandwidth) || 1.0,
          q: (b.q === null || b.q === undefined) ? null : Number(b.q),
          channel: (b.channel === null || b.channel === undefined) ? null : Number(b.channel),
        })),
        preampDb: eqPreampAuto ? null : Number(eqPreampDb) || 0,
        preampAuto: !!eqPreampAuto,
        strength: eqStrength,
      });
      if (Array.isArray(res) && res.length === 2) {
        const [eff, autoW] = res;
        eqPreampEffectief = Number(eff) || 0;
        eqPreampAutoWaarde = Number(autoW) || 0;
        if (eqPreampAuto) eqPreampDb = Math.round(eqPreampEffectief * 10) / 10;
      }
    } catch (e) {
      console.error('Failed to set EQ:', e);
    }
  }
  function setEqPreampAuto(aan) { eqPreampAuto = !!aan; updateEq(); }
  function setEqPreampDb(v) { eqPreampDb = Math.max(-24, Math.min(6, Number(v) || 0)); eqPreampAuto = false; updateEq(); }
  function setEqStrength(v) { eqStrength = Math.max(0, Math.min(100, Math.round(Number(v)))); if (!Number.isFinite(eqStrength)) eqStrength = 100; updateEq(); }

  function onEqBandChange() {
    eqBands = eqBands; // Svelte-reactiviteit na mutatie van een band-object
    updateEq();
  }

  // Luisterprofielen (0.7.47). Bewust GEEN correcties per koptelefoonmodel:
  // die zouden gemeten moeten zijn, en verzinnen we niet. Dit zijn eerlijke,
  // algemeen omschreven correcties voor de twee situaties waarin een huisorgel
  // meestal klinkt (sinds 0.7.76 alleen Hoofdtelefoon en Luidsprekers). Ze vullen de banden; daarna is alles nog met de hand bij
  // te stellen.
  $: eqProfielen = [
    // Hoofdtelefoon: de 16' dreunt op een hoofdtelefoon veel eerder dan in een
    // kerk, en het bovenwerk wordt scherp omdat er geen ruimte tussen zit.
    { id: 'headphones', label: $t('eq.profile_headphones'), bands: [
      { enabled: true, band_type: 'lowshelf',  freq: 120,  gain_db: -3.0, bandwidth: 1.0, channel: null },
      { enabled: true, band_type: 'peak',      freq: 3000, gain_db: -2.0, bandwidth: 1.5, channel: null },
      { enabled: true, band_type: 'highshelf', freq: 8000, gain_db:  1.5, bandwidth: 1.0, channel: null },
    ] },
    // Luidsprekers: neutraal vertrekpunt (de kerkakoestiek zit al in de
    // opname); per orgel en per kamer daarna met de hand bij te stellen.
    { id: 'speakers', label: $t('eq.profile_speakers'), bands: [
      { enabled: true, band_type: 'lowshelf',  freq: 200,  gain_db: 0, bandwidth: 1.0, channel: null },
      { enabled: true, band_type: 'peak',      freq: 1000, gain_db: 0, bandwidth: 2.0, channel: null },
      { enabled: true, band_type: 'highshelf', freq: 4000, gain_db: 0, bandwidth: 1.0, channel: null },
    ] },
  ];
  function pasEqProfielToe(id) {
    const p = eqProfielen.find(x => x.id === id);
    if (!p) return;
    eqBands = p.bands.map(b => ({ ...b }));
    eqEnabled = true;
    updateEq();
  }

  function addEqBand(detail = null) {
    if (eqBands.length >= 32) return;
    eqBands = [...eqBands, nieuweEqBand(detail)];
    updateEq();
  }

  function removeEqBand(idx) {
    eqBands = eqBands.filter((_, i) => i !== idx);
    updateEq();
  }
  // Nieuwe peak-band (Q 1 ≈ 1,4 octaaf); uit de grafiek komt de plek mee (0.7.79).
  const nieuweEqBand = (detail = null) => ({
    enabled: true, band_type: 'peak',
    freq: Math.max(20, Math.min(20000, Number(detail?.freq) || 1000)),
    gain_db: Math.max(-24, Math.min(24, Number(detail?.gain_db) || 0)),
    bandwidth: qToBw(1.0), q: 1.0, channel: null,
  });

  // ---- Uitgangscorrectie per uitvoerprofiel (0.7.77) ----
  // Hoort bij de uitgang (hoofdtelefoon/luidsprekers), niet bij het orgel.
  // Rust is de eigenaar (audio_config.json) en volgt het actieve profiel; dit
  // venster bewerkt de soort `outEqKind` en haalt de stand op via get_output_eq.
  let outEqKind = 'speakers';
  let outEqVolgActief = true;     // tot de gebruiker zelf een soort kiest
  let outEq = null;               // OutputEqDto van outEqKind
  let outEqBands = [];
  let outEqMelding = '';
  let outEqLadenVoor = '';
  $: if (outEqVolgActief && audioProfiles?.active && audioProfiles.active !== outEqKind) outEqKind = audioProfiles.active;
  $: outEqSleutel = `${outEqKind}|${audioStatusKey}`;
  $: if (outEqSleutel !== outEqLadenVoor) { outEqLadenVoor = outEqSleutel; laadOutEq(); }
  // "(gewijzigd)": banden wijken af van de gekozen gemeten preset.
  $: outEqGewijzigd = !!(outEq?.preset_id && !bandenGelijkAanPreset(outEqBands, presetBijId(outEq.preset_id)));
  $: eqAlgemeneProfielen = eqProfielen.map((p) => ({ id: 'algemeen/' + p.id, label: p.label, banden: p.bands, preamp: null }));

  function bandenGelijkAanPreset(banden, preset) {
    if (!preset) return true;
    const ref = presetNaarBanden(preset);
    if (ref.length !== banden.length) return false;
    return ref.every((r, i) => {
      const b = banden[i];
      return b && b.enabled && b.band_type === r.band_type && Math.abs(Number(b.freq) - r.freq) < 0.5
        && Math.abs(Number(b.gain_db) - r.gain_db) < 0.05 && b.q != null && Math.abs(Number(b.q) - r.q) < 0.005 && b.channel == null;
    });
  }
  function kiesOutEqKind(kind) { outEqVolgActief = false; outEqKind = kind; outEqMelding = ''; }
  async function laadOutEq() {
    if (!outEqKind) return;
    if (!eigenPresetsGeladen) { eigenPresetsGeladen = true; laadEigenPresets(); }
    try {
      const d = await invoke('get_output_eq', { kind: outEqKind });
      outEq = d; outEqBands = Array.isArray(d?.bands) ? d.bands : [];
    } catch (e) { console.error('get_output_eq:', e); }
  }
  function outEqPayload(extra = {}) {
    return {
      kind: outEqKind,
      enabled: !!outEq.enabled,
      bands: outEqBands.map((b) => ({
        enabled: !!b.enabled, band_type: b.band_type, freq: Number(b.freq) || 1000, gain_db: Number(b.gain_db) || 0,
        bandwidth: Number(b.bandwidth) || 1.0, q: (b.q === null || b.q === undefined) ? null : Number(b.q),
        channel: (b.channel === null || b.channel === undefined) ? null : Number(b.channel),
      })),
      preampDb: outEq.preamp_auto ? null : (Number(outEq.preamp_db) || 0),
      preampAuto: !!outEq.preamp_auto,
      presetId: outEq.preset_id ?? null,
      presetNaam: outEq.preset_naam ?? null,
      strength: Number.isFinite(Number(outEq.strength)) ? Number(outEq.strength) : 100,
      ...extra,
    };
  }
  // ---- Eigen presets en exporteren (0.7.80) ----
  let eigenPresets = [];
  let eigenPresetsGeladen = false;
  $: eigenVoorKiezer = (eigenPresets || []).map((p) => ({ id: p.id, naam: p.naam, banden: p.bands || [], preamp: p.preamp_db, preampAuto: p.preamp_auto !== false }));
  async function laadEigenPresets() {
    try { eigenPresets = await invoke('list_own_eq_presets'); } catch (e) { eigenPresets = []; }
  }
  async function bewaarEigenPreset(naam) {
    if (!outEq) return;
    try {
      const p = await invoke('save_own_eq_preset', {
        naam: String(naam || outEq.preset_naam || 'EQ').trim(),
        bands: outEqPayload().bands,
        preampDb: outEq.preamp_auto ? null : (Number(outEq.preamp_db) || 0),
        preampAuto: !!outEq.preamp_auto,
      });
      await laadEigenPresets();
      outEq = { ...outEq, preset_id: p.id, preset_naam: p.naam };
      slaOutEqOp();
      outEqMelding = tx('eq.preset_saved').replace('{name}', p.naam);
    } catch (e) {
      // Opslaan mislukt (bv. map niet schrijfbaar): de banden toch toepassen,
      // anders toont de grafiek iets anders dan er klinkt (reviewbevinding).
      outEqMelding = String(e);
      slaOutEqOp();
    }
  }
  async function verwijderEigenPreset(id) {
    try {
      eigenPresets = await invoke('delete_own_eq_preset', { id });
      // Was dit de actieve preset: label en bewaarde id wissen (banden blijven).
      if (outEq?.preset_id === id) { outEq = { ...outEq, preset_id: null, preset_naam: null }; slaOutEqOp(); }
    } catch (e) { outEqMelding = String(e); }
  }
  // Luidsprekerpreset (0.7.81): naam uit de catalogus → tekst ophalen → parsen → toepassen.
  async function haalLuidsprekerPresetOp(e) {
    const d = e.detail;
    if (!outEq || !d?.pad) return;
    // Soort + audioprofiel op het moment van klikken: wisselt dat tijdens het
    // ophalen (tot 15 s), dan niet op het verkeerde profiel toepassen.
    const sleutel = outEqSleutel;
    outEqMelding = tx('eq.fetching');
    try {
      const tekst = await invoke('fetch_speaker_eq', { pad: d.pad, commit: luidsprekerBron.commit });
      if (outEqSleutel !== sleutel) return;
      const r = parseParametricEqTxt(tekst);
      pasOutEqPresetToe({ detail: {
        id: d.id, naam: d.naam, banden: r.banden, preamp: r.preamp, bron: 'spinorama',
        melding: tx('eq.fetched').replace('{name}', d.naam).replace('{n}', r.banden.length),
      } });
    } catch (err) {
      if (outEqSleutel !== sleutel) return;
      const code = err instanceof Error ? err.message : String(err);
      const vertaalSleutel = `eq.import_err_${code}`;
      const vertaald = tx(vertaalSleutel);
      outEqMelding = tx('eq.fetch_failed').replace('{error}', vertaald === vertaalSleutel ? code : vertaald);
    }
  }
  async function exporteerOutEq() {
    if (!outEq) return;
    try {
      const { save } = await import('@tauri-apps/plugin-dialog');
      const basis = String(outEq.preset_naam || 'eq-preset').replace(/[\\/:*?"<>|]/g, '_');
      const path = await save({
        defaultPath: `${basis}.txt`,
        filters: [{ name: 'AutoEq / Equalizer APO', extensions: ['txt'] }, { name: 'JSON', extensions: ['json'] }],
      });
      if (!path) return;
      // De export bevat de ONGESCHAALDE banden (de preset); de voorversterking
      // moet daar dan ook bij horen: bij Auto opnieuw uit die banden berekend
      // (outEq.preamp_db hoort bij de geschaalde stand — reviewbevinding).
      const preVol = outEq.preamp_auto ? autoPreampDb(outEqBands, Math.max(1, audioChannelCount || 2), sampleRate || 48000) : (Number(outEq.preamp_db) || 0);
      const pre = outEq.preamp_auto ? null : preVol;
      const r = /\.json$/i.test(path)
        ? { tekst: exportEigenJson(outEqBands, pre, !!outEq.preamp_auto, outEq.preset_naam), overgeslagen: 0 }
        : exportParametricEqTxt(outEqBands, preVol);
      await invoke('save_text_file', { path, text: r.tekst });
      outEqMelding = tx('eq.exported').replace('{path}', path) + (r.overgeslagen ? ' ' + tx('eq.export_skipped').replace('{n}', r.overgeslagen) : '');
    } catch (e) { outEqMelding = String(e); }
  }
  // Voorvertoning tijdens slepen in de grafiek (0.7.79): alleen naar de
  // audiothread (persist: false), hooguit ~20/s; de definitieve stand komt bij
  // loslaten via slaOutEqStraks/slaOutEqOp.
  let outEqVoorvertoningBezig = false;
  async function voorvertoonOutEq() {
    if (!outEq || outEqVoorvertoningBezig) return;
    outEqVoorvertoningBezig = true;
    try {
      const d = await invoke('set_output_eq', outEqPayload({ persist: false }));
      if (d && outEq) outEq = { ...outEq, preamp_db: d.preamp_db, preamp_auto_waarde: d.preamp_auto_waarde };
    } catch (e) { console.warn('voorvertoning:', e); }
    finally { outEqVoorvertoningBezig = false; }
  }
  async function slaOutEqOp(extra = {}) {
    if (!outEq) return;
    if (outEqSaveTimer) { clearTimeout(outEqSaveTimer); outEqSaveTimer = null; }
    try {
      const d = await invoke('set_output_eq', outEqPayload(extra));
      // Alleen de scalaire velden overnemen (effectieve voorversterking,
      // Auto-waarde); de banden blijven de lokale lijst, anders zet een
      // oudere respons een schuif even terug.
      outEq = d;
      meldOutEqGewijzigd();
    } catch (e) { console.error('set_output_eq:', e); }
  }
  function pasOutEqPresetToe(e) {
    const d = e.detail;
    outEqBands = d.banden.map((b) => ({ ...b }));
    // Gemeten/algemeen/import: Auto; een eigen preset krijgt zijn bewaarde stand terug.
    const auto = d.bron !== 'eigen' || d.preampAuto !== false;
    outEq = { ...outEq, enabled: true, preamp_auto: auto, preamp_db: auto ? outEq.preamp_db : (Number(d.preamp) || 0),
              preset_id: d.id ?? null, preset_naam: d.naam ?? null };
    outEqMelding = d.melding || '';
    if (d.bron === 'import') {
      // Een geïmporteerd bestand meteen als eigen preset bewaren (dat slaat ook op).
      bewaarEigenPreset(d.naam);
      return;
    }
    slaOutEqOp();
  }
  function outEqPreamp(e) {
    if (e.detail.auto) outEq.preamp_auto = true;
    else { outEq.preamp_auto = false; if (e.detail.db != null) outEq.preamp_db = e.detail.db; }
    slaOutEqOp();
  }
  // Sliderbewegingen: niet elke stap een schrijfactie naar audio_config.json
  // (zelfde patroon als bewaarWindStraks); de laatste stand gaat na 150 ms.
  let outEqSaveTimer = null;
  function slaOutEqStraks() {
    if (outEqSaveTimer) clearTimeout(outEqSaveTimer);
    outEqSaveTimer = setTimeout(() => { outEqSaveTimer = null; slaOutEqOp(); }, 150);
  }

  let reverbIrLoaded = false;
  let reverbIrName = '';
  // Volledig pad van het geladen IR-bestand; wordt per orgel gepersisteerd en
  // bij orgel-load/audiowissel automatisch herladen (voorheen: irPath ging als
  // null de opslag in en was de eigen galm na elke herstart weg).
  let reverbIrPath = null;
  // Default 'algorithmic': convolutie zonder geladen IR-bestand gaf vroeger
  // helemaal geen galm ("galm werkt niet"). De engine valt inmiddels ook zelf
  // terug op de algoritmische galm zolang er geen IR geladen is.
  let reverbType = 'algorithmic'; // 'convolution' of 'algorithmic'
  // Preset-index 0..N-1 = vaste preset (zonder schuiven); -1 = "Eigen":
  // vrij instelbaar met schuiven, per orgel vastgelegd.
  let reverbPreset = 1; // 0=Kleine Kapel, 1=Dorpskerk, etc.; -1=Eigen
  let reverbRt60 = 2.0;
  let reverbPreDelay = 25;
  let reverbDamping = 50;
  let reverbRoomSize = 80;

  // Reverb wordt per orgel opgeslagen in de backend (.jm-settings.json) en bij load geladen
  // via loadAudioSettingsForOrgan() — niet meer in een globale localStorage-key.
  // Bewaart de volledige reverb-configuratie (incl. mix) naar de backend voor per-orgel opslag.
  function persistReverbConfig() {
    invoke('persist_reverb_config', {
      reverbType,
      // null in de opslag = "Eigen" (vrije schuifwaarden van dit orgel)
      preset: reverbPreset >= 0 ? reverbPreset : null,
      rt60: reverbRt60,
      preDelayMs: reverbPreDelay,
      damping: reverbDamping,
      roomSize: reverbRoomSize,
      mix: reverb,
      irPath: reverbIrPath,
    }).catch(console.error);
    meldKlank();
  }

  // Reactief ($t) zodat de namen de taalkeuze volgen; de markup leest `.name`,
  // de functies hieronder lezen alleen de numerieke velden (index blijft gelijk).
  $: reverbPresets = [
    { name: $t('reverb.preset_small_chapel'), rt60: 1.2, preDelay: 10, damping: 60, roomSize: 50 },
    { name: $t('reverb.preset_village_church'), rt60: 2.0, preDelay: 25, damping: 50, roomSize: 80 },
    { name: $t('reverb.preset_large_church'), rt60: 3.5, preDelay: 40, damping: 40, roomSize: 120 },
    { name: $t('reverb.preset_cathedral'), rt60: 6.0, preDelay: 60, damping: 30, roomSize: 180 },
    { name: $t('reverb.preset_gothic_cathedral'), rt60: 10.0, preDelay: 80, damping: 20, roomSize: 250 },
    { name: $t('reverb.preset_concert_hall'), rt60: 2.2, preDelay: 30, damping: 50, roomSize: 100 },
  ];

  // Heeft deze sampleset de kerkakoestiek zelf al in het geluid? Dat is zo
  // zodra er release-opnamen zijn: de uitklank van de pijp in de ruimte.
  $: natteSampleset = (organInfo?.release_pipes || 0) > 0;

  /// Terug naar wat de sampleset zelf opgenomen heeft: alle kunstmatige galm
  /// eraf. Eén klik, zodat een misgelopen preset geen zoekplaatje wordt.
  function reverbTerugNaarOpname() {
    reverb = 0;
    onReverbChange();
    if (reverbType === 'algorithmic') updateAlgorithmicReverb();
    else persistReverbConfig();
  }

  async function updateAlgorithmicReverb(usePreset = false) {
    persistReverbConfig();
    try {
      await invoke('set_algorithmic_reverb', {
        preset: usePreset ? reverbPreset : null,
        rt60: reverbRt60,
        preDelayMs: reverbPreDelay,
        damping: reverbDamping / 100,
        roomSize: reverbRoomSize / 100,
        mix: reverb / 100,
      });
    } catch (e) {
      console.error('Failed to set algorithmic reverb:', e);
    }
  }

  async function switchReverbType(type) {
    reverbType = type;
    persistReverbConfig();
    try {
      await invoke('set_reverb_type', { algorithmic: type === 'algorithmic' });
      if (type === 'algorithmic') {
        await updateAlgorithmicReverb(true);
      }
    } catch (e) {
      console.error('Failed to switch reverb type:', e);
    }
  }

  function applyReverbPreset(idx) {
    reverbPreset = idx;
    if (idx >= 0) {
      // Vaste preset: canonieke waarden toepassen; schuiven blijven verborgen.
      const p = reverbPresets[idx];
      reverbRt60 = p.rt60;
      reverbPreDelay = p.preDelay;
      reverbDamping = p.damping;
      reverbRoomSize = p.roomSize;
    }
    // Eigen (-1): huidige schuifwaarden zijn het vertrekpunt en worden per
    // orgel vastgelegd via persistReverbConfig (in updateAlgorithmicReverb).
    updateAlgorithmicReverb(idx >= 0);
  }

  // Stuur de (opgeslagen) reverb-instellingen naar de audio-engine. Nodig bij
  // opstarten en na elke organ-(her)load: een verse audio-thread start altijd op
  // standaard (convolutie zonder IR, mix 0) = geen galm. Zonder dit hoorde je
  // niets ondanks de UI-keuze "Algoritmisch + preset".
  async function applyReverbToBackend() {
    try {
      await invoke('set_reverb_type', { algorithmic: reverbType === 'algorithmic' });
      // FDN-parameters altijd meesturen: bij 'convolution' zonder geladen IR
      // valt de engine terug op de algoritmische galm, en die moet dan de
      // ingestelde ruimte/mix volgen in plaats van de fabrieksdefaults.
      await invoke('set_algorithmic_reverb', {
        preset: null,
        rt60: reverbRt60,
        preDelayMs: reverbPreDelay,
        damping: reverbDamping / 100,
        roomSize: reverbRoomSize / 100,
        mix: reverb / 100,
      });
      if (reverbType !== 'algorithmic') {
        // Convolutie: opgeslagen IR automatisch herladen (verse audio-thread
        // start altijd zonder IR) en de mix toepassen.
        if (reverbIrPath) {
          try {
            await invoke('load_impulse_response', { path: reverbIrPath });
            reverbIrLoaded = true;
            reverbIrName = reverbIrPath.split(/[/\\]/).pop();
          } catch (e) {
            console.error('Opgeslagen IR niet te herladen (bestand verplaatst?):', e);
          }
        }
        await invoke('set_reverb_mix', { mix: reverb / 100 });
      }
    } catch (e) {
      console.error('Failed to apply reverb to backend:', e);
    }
  }

  // Pas de reverb toe bij een échte laad-/wisselgebeurtenis (orgelnaam of type),
  // NIET bij elke organInfo-poll (300ms) — anders zou set_algorithmic_reverb de
  // FDN-delaylijnen telkens wissen en de galm-staart kapotmaken.
  let lastReverbAppliedKey = null;
  $: {
    const key = organInfo ? `${organInfo.name}|${reverbType}` : null;
    if (key && key !== lastReverbAppliedKey) {
      lastReverbAppliedKey = key;
      // Secundair venster pusht niet: het hoofdvenster heeft de galm al gezet;
      // een tweede set_algorithmic_reverb zou de galmstaart wissen.
      if (!secondary) applyReverbToBackend();
    }
  }

  // Swell box (zwelkast) state
  let divisionVolumes = {};
  let swellBindings = {};
  let swellEnabled = {};
  let swellMinDb = {};      // per division: min dB when closed
  let swellFilterCutoff = {}; // per division: filter cutoff when closed (Hz)
  let learningSwellDivision = null;
  let swellLearnStep = 0;
  let swellPollInterval = null;

  // Zwel-config (min-dB + filter) wordt per orgel in de backend opgeslagen en in
  // loadAudioSettingsForOrgan() geladen — niet meer in een globale localStorage-key.

  function getSwellMinDb(div) { return swellMinDb[div] ?? -20; }
  function getSwellFilterCutoff(div) { return swellFilterCutoff[div] ?? 800; }

  async function updateSwellConfig(divisionName) {
    const minDb = getSwellMinDb(divisionName);
    const cutoff = getSwellFilterCutoff(divisionName);
    try {
      // set_swell_config schrijft de per-orgel opslag-spiegel in de backend.
      await invoke('set_swell_config', { division: divisionName, minDb, filterCutoff: cutoff });
      dispatch('refreshMidiMappings'); // autosave
    } catch (e) {
      console.error('Failed to set swell config:', e);
    }
  }

  // (Verouderd per-divisie wind-model verwijderd — het actieve systeem is de wind-GROEP-config
  // hieronder. De oude globale key 'jm-orgue-wind-config' wordt niet meer gebruikt.)

  // Stereo pan per division (-100..100). Per orgel opgeslagen in de backend (.jm-settings.json);
  // geladen in loadAudioSettingsForOrgan() — niet meer in een globale localStorage-key.
  let divisionPans = {};

  function getDivisionPan(div) { return divisionPans[div] ?? 0; }
  function formatPan(v, _t = $t) {
    if (v === 0) return _t('pan.center');
    if (v < 0) return _t('pan.left').replace('{n}', String(Math.abs(v)));
    return _t('pan.right').replace('{n}', String(v));
  }
  function onPanChange(div, value) {
    divisionPans[div] = value;
    divisionPans = divisionPans;
    // set_division_pan schrijft de per-orgel opslag-spiegel in de backend (geen localStorage meer).
    invoke('set_division_pan', { division: div, pan: value / 100 }).catch(() => {});
  }

  // ============ Wind-groep toewijzing per divisie ============
  // Default: divisie i → groep i (eigen wind-reservoir). Twee divisies met dezelfde
  // groep delen één reservoir (gecombineerd voice-count).
  // Wind-groep toewijzing, aantal groepen en groep-config worden per orgel in de backend
  // bewaard en in loadAudioSettingsForOrgan() geladen — niet meer in globale localStorage-keys.
  let divisionWindGroups = {};  // { divisionName: groupIndex (0-based) }
  let numWindGroups = 8;
  let windGroupConfig = {};     // { groupIdx: { enabled, reservoir, damping, maxSag } }

  invoke('get_num_wind_groups').then(n => {
    if (typeof n === 'number' && n >= 1 && n <= 8) numWindGroups = n;
  }).catch(() => {});

  function getWindGroup(div, divIdx) {
    const v = divisionWindGroups[div];
    if (typeof v === 'number') return Math.min(v, numWindGroups - 1);
    return Math.min(divIdx, numWindGroups - 1);
  }
  // De backend houdt de windinstellingen in zijn per-orgel-spiegel, maar die
  // belandt pas op schijf bij een opslagronde. Een sliderbeweging zelf mag
  // daar niet elke stap een schrijfactie van maken: 800 ms na de laatste
  // wijziging is genoeg.
  let windPersistTimer = null;
  function bewaarWindStraks() {
    if (windPersistTimer) clearTimeout(windPersistTimer);
    windPersistTimer = setTimeout(() => {
      windPersistTimer = null;
      dispatch('persistSettings');
    }, 800);
  }

  function onWindGroupChange(div, value) {
    const v = parseInt(value, 10);
    divisionWindGroups[div] = v;
    divisionWindGroups = divisionWindGroups;
    // set_division_wind_group schrijft de per-orgel state in de backend (geen localStorage meer).
    invoke('set_division_wind_group', { division: div, group: v }).catch(console.error);
    // Reapply de wind-config van de NIEUWE groep op deze divisie (zodat de slider-waarden kloppen)
    pushWindGroupConfig(v);
    bewaarWindStraks();
  }

  function onNumWindGroupsChange(value) {
    const n = parseInt(value, 10);
    numWindGroups = n;
    invoke('set_num_wind_groups', { count: n }).catch(console.error);
    // De backend klemt divisies boven het nieuwe maximum terug; dat hier ook
    // doen, anders wijst het overzicht naar groepen die niet meer bestaan.
    for (const naam of Object.keys(divisionWindGroups)) {
      if (divisionWindGroups[naam] > n - 1) divisionWindGroups[naam] = n - 1;
    }
    divisionWindGroups = divisionWindGroups;
    bewaarWindStraks();
  }

  // Afgeleide toewijzing. Dit MOET een reactieve afgeleide zijn en geen
  // functie-aanroep in de markup: Svelte kijkt alleen naar de variabelen die
  // letterlijk in de template staan, dus `getWindGroup(...)` in het overzicht
  // ververste niet wanneer je bij een klavier een andere windgroep koos - het
  // oude overzicht bleef staan tot je van orgel wisselde.
  $: windGroepPerDivisie = (organInfo?.divisions || []).map((d, i) => {
    const v = divisionWindGroups[d.name];
    return Math.min(typeof v === 'number' ? v : i, Math.max(0, numWindGroups - 1));
  });
  $: divisiesPerWindGroep = Array.from(
    { length: Math.max(1, Math.min(numWindGroups, 8)) },
    (_, g) => (organInfo?.divisions || []).filter((_d, i) => windGroepPerDivisie[i] === g));

  // Live stand van de balgen (druk, klinkende pijpen, toonhoogteverschil).
  // Alleen pollen zolang het scherm waar de meter staat open is.
  let windStatus = { groups: [], divisions: [] };
  let windLivePoll = null;
  $: {
    if (!secondary && activeView === 'orgel-instellingen' && !windLivePoll) {
      windLivePoll = setInterval(pollWindLive, 250);
    } else if ((secondary || activeView !== 'orgel-instellingen') && windLivePoll) {
      clearInterval(windLivePoll);
      windLivePoll = null;
      windStatus = { groups: [], divisions: [] };
    }
  }
  async function pollWindLive() {
    try { windStatus = await invoke('get_wind_status'); } catch (e) { /* polling */ }
  }
  onDestroy(() => {
    if (windLivePoll) clearInterval(windLivePoll);
    if (windPersistTimer) clearTimeout(windPersistTimer);
  });

  // Als afgeleide, niet als functie-aanroep in de markup: dezelfde valkuil als
  // hierboven. Svelte ververst een `{windDruk(g)}` in het scherm niet wanneer
  // alleen `windStatus` verandert, want die naam staat dan nergens in de
  // template - de meter bleef daardoor op 100 % staan terwijl de motor al
  // netjes 92 % rapporteerde.
  $: windMeters = Array.from({ length: 8 }, (_, g) => {
    const w = (windStatus.groups || [])[g];
    const druk = w?.pressure ?? 1.0;
    return {
      druk,
      stemmen: w?.voices ?? 0,
      verbruik: w?.verbruik ?? 0,
      cent: w?.cents ?? 0,
      // Balkvulling: volle druk = vol, de laagst instelbare druk (-30 %) = leeg.
      balk: Math.max(0, Math.min(100, (1 - (1 - druk) / 0.35) * 100)),
    };
  });
  // Per lade (divisie): druk nu en de vastgehouden dip van de laatste 0,3 s,
  // zodat een schrik van 50-150 ms ook op het scherm te zien is.
  $: windLaden = (windStatus.divisions || []).map(d => ({
    druk: d.pressure ?? 1.0,
    dip: d.dip ?? 1.0,
    balk: Math.max(0, Math.min(100, (1 - (1 - (d.pressure ?? 1)) / 0.15) * 100)),
    dipPos: Math.max(0, Math.min(100, (1 - (1 - (d.dip ?? 1)) / 0.15) * 100)),
    prestant: d.cents_prestant ?? 0,
    fluit: d.cents_fluit ?? 0,
  }));
  // Wat de ingestelde maximale daling in de praktijk betekent.
  // Bij "vol werk" (het pleno van de groep) zakt de druk de HELFT van de
  // maximale daling; een 8'-prestant rond c' doet dan 0,8 cent per procent,
  // een fluit of mixtuur in het discant 1,75x zoveel, een tongwerk niets.
  // De dB-waarde (amplitude ≈ druk², dus 1 − daling bij de halve daling) klopt
  // met dezelfde halvering.
  function windMaxCent(pct) { return (pct * 0.4).toFixed(0); }
  function windMaxCentFluit(pct) { return (pct * 0.7).toFixed(0); }
  function windMaxDb(pct) { return (-20 * Math.log10(1 - pct / 100)).toFixed(1); }

  function getWindGroupEnabled(g) { return windGroupConfig[g]?.enabled === true; }
  function getWindGroupReservoir(g) { return windGroupConfig[g]?.reservoir ?? 0.5; }
  function getWindGroupDamping(g) { return windGroupConfig[g]?.damping ?? 0.5; }
  function getWindGroupMaxSag(g) { return windGroupConfig[g]?.maxSag ?? 5; }
  // Nieuwe groep: Hollands karakter, model uit, 5 % maximale daling.
  const WIND_STD = { enabled: false, reservoir: 0.5, damping: 0.5, maxSag: 5, karakter: 1, stoot: 1.2, kanaal: 0.8, doffer: 0.7, verschil: 1.0, tongwerkApart: true };
  // Wat een karakter met de drie schuiven zou doen (knop 'Voorkeuze toepassen').
  // Spaanbalgen zijn de kleine, nerveuze balg (0,5: 6 Hz, en "vol werk" =
  // het pleno); de magazijnbalg met ventilator is groot en rustig (1,0).
  const WIND_VOORKEUZE = { 0: { reservoir: 1.0, damping: 0.6, maxSag: 3 }, 1: { reservoir: 0.5, damping: 0.25, maxSag: 6 } };
  function windConfigNaarBackend(g, cfg) {
    return {
      group: g, enabled: cfg.enabled === true,
      reservoir_size: cfg.reservoir ?? 0.5, damping: cfg.damping ?? 0.5, max_sag: cfg.maxSag ?? 5,
      karakter: cfg.karakter ?? 1, stoot: cfg.stoot ?? 1.2, kanaal: cfg.kanaal ?? 0.8,
      doffer: cfg.doffer ?? 0.7, verschil: cfg.verschil ?? 1.0, tongwerk_apart: cfg.tongwerkApart !== false,
    };
  }

  function saveWindGroupConfig(groupIdx) {
    // Per orgel opslaan in de backend. Bewaar de hele config of (indien meegegeven) één groep.
    const groups = groupIdx === undefined ? Object.keys(windGroupConfig) : [groupIdx];
    for (const gk of groups) {
      const g = parseInt(gk, 10);
      const cfg = windGroupConfig[g];
      if (!cfg) continue;
      invoke('persist_wind_group_config', { config: windConfigNaarBackend(g, cfg) }).catch(console.error);
    }
  }

  /// Stuur de wind-config van een groep naar de audio thread.
  /// Backend `set_wind_model` neemt een divisie-naam aan, maar onder de motorkap stuurt het
  /// naar de groep waaraan die divisie is toegewezen. We pakken dus een willekeurige divisie
  /// uit deze groep en sturen daarmee.
  function pushWindGroupConfig(groupIdx) {
    if (!organInfo?.divisions) return;
    const divInGroup = organInfo.divisions.find((d, i) => getWindGroup(d.name, i) === groupIdx);
    if (!divInGroup) return;
    const cfg = windGroupConfig[groupIdx] ?? WIND_STD;
    invoke('set_wind_model', { division: divInGroup.name, config: windConfigNaarBackend(groupIdx, cfg) }).catch(console.error);
  }

  function updateWindGroup(groupIdx, patch) {
    windGroupConfig[groupIdx] = { ...(windGroupConfig[groupIdx] ?? WIND_STD), ...patch };
    windGroupConfig = windGroupConfig;
    saveWindGroupConfig(groupIdx);
    pushWindGroupConfig(groupIdx);
    bewaarWindStraks();
  }

  // Pas de opgeslagen divisie→wind-groep toewijzing toe vanuit de backend (per orgel).
  // De groep-config + UI-waarden worden in loadAudioSettingsForOrgan() geladen en toegepast.
  // De windtoewijzing wordt samen met de overige instellingen hersteld, zodat
  // App ook op deze stap kan wachten voordat automatisch opslaan weer mag.

  // ============ Multi-channel surround + C/Cis-lade spreiding ============
  // Per divisie een vrije set fysieke output-kanalen (1 t/m alle). Leeg = standaard voorste paar.
  let divisionOutputChannels = {}; // { divName: [chIdx, ...] }
  let divisionCcis = {};           // { divName: bool } — C/Cis-spreiding aan/uit
  let ccisStrength = 70;           // 0..100 (UI) → 0..1 backend
  let ccisFalloff = 60;            // 0..100 (UI) → 0..1 backend
  let ccisSwap = false;
  // Kanaalaantal van de lopende stream: gelatcht uit de status-poll (blijft
  // stabiel tijdens het korte 'geen player'-venster van een ASIO-wissel of
  // noodherstel), met de eenmalige query als bootstrap vóór de eerste poll.
  let lastKnownChannels = 0;
  let queriedChannelCount = 0;
  $: if (audioChannels > 0) lastKnownChannels = audioChannels;
  $: audioChannelCount = lastKnownChannels || queriedChannelCount || 2;

  // Output-kanalen, C/Cis-aan/uit per divisie en C/Cis-spreiding worden per orgel in de backend
  // bewaard (apply_saved_output_channels) en in loadAudioSettingsForOrgan() voor de UI geladen —
  // niet meer in globale localStorage-keys.

  invoke('query_audio_channel_count').then(c => { queriedChannelCount = c; }).catch(() => {});

  // Neutrale uitgangsnamen: bij stereo Links/Rechts, anders 'Uitgang N' — op een
  // 8-kanaals interface zijn het uitgangen 3…8, geen 7.1-luidsprekers.
  function channelLabel(ch, total) {
    if (total <= 2) return ch === 0 ? $t('settings.channel_left') : ch === 1 ? $t('settings.channel_right') : $t('settings.channel_n').replace('{n}', ch + 1);
    return $t('settings.channel_n').replace('{n}', ch + 1);
  }

  // Spiegel van de per-klavier-kanalen verversen wanneer een ander venster ze
  // wijzigde (alleen lezen; apply_saved_output_channels niet opnieuw draaien).
  let routingReadGeneration = 0;
  let routingReadyFor = null;
  let routingReadError = '';
  let routingNeedsReload = false;
  let routingWritePending = false;
  let routingWrite = null;
  export function pendingDivisionOutputs() { return routingWrite; }
  $: routingContext = organInfo?.id ? JSON.stringify([organInfo.id, organLoadEpoch, audioEpoch, audioProfiles?.active]) : null;
  $: basicRoutingOpen = simpleMode && !secondary && activeView === 'basisinstellingen' && !showOrganBrowser;
  $: if (routingContext && !audioProfileSwitching && (basicRoutingOpen || divisionChannelsVersion > 0)) refreshDivisionChannelMirror();
  async function refreshDivisionChannelMirror() {
    const generation = ++routingReadGeneration;
    const context = routingContext;
    routingReadyFor = null;
    routingReadError = '';
    routingNeedsReload = false;
    let restored = !basicRoutingOpen;
    try {
      if (basicRoutingOpen) {
        await tick();
        await organSettingsPromise;
        restored = true;
      }
      const chans = await invoke('get_division_output_channels');
      if (generation !== routingReadGeneration || context !== routingContext || audioProfileSwitching) return;
      const m = {};
      organInfo.divisions.forEach((d, i) => { if (Array.isArray(chans[i]) && chans[i].length) m[d.name] = chans[i]; });
      divisionOutputChannels = m;
      routingReadyFor = context;
    } catch (e) {
      if (generation === routingReadGeneration && context === routingContext) {
        routingReadError = String(e);
        routingNeedsReload = !restored;
      }
    }
  }

  function getDivisionChannels(div) {
    const c = divisionOutputChannels[div];
    return Array.isArray(c) ? c : [];
  }

  // Uitgangspaar voor het hele orgel (Algemene instellingen → Audio-uitvoer):
  // één keuze "kanalen 1–2 / 3–4 / …" die alle klavieren tegelijk zet. Wie
  // klavieren over verschillende uitgangen verdeelt (per-klavier-instelling
  // onder MIDI-kanaal per klavier) ziet hier "aangepast".
  $: outputChannelTotal = Math.max(2, audioChannelCount);

  // Luidspreker-testsignaal (0.7.47): stuurt geluid naar precies één uitgang,
  // zodat je kunt horen welke stekker in welke kast zit. null = uit.
  let testSignaalKanaal = null;
  let testSignaalSoort = 0;
  async function zetTestsignaal(kanaal) {
    // Nogmaals op hetzelfde kanaal = uit (de knop is een schakelaar).
    const doel = (testSignaalKanaal === kanaal) ? null : kanaal;
    try {
      await invoke('set_output_test_signal', { channel: doel, kind: testSignaalSoort, levelDb: -20 });
      testSignaalKanaal = doel;
    } catch (e) { console.error('Testsignaal mislukt:', e); }
  }
  // Nooit met een lopend testsignaal blijven zitten: bij het verlaten van het
  // instellingenscherm of het sluiten van het venster gaat hij uit.
  $: if (activeView !== 'algemene-instellingen' && testSignaalKanaal !== null) zetTestsignaal(testSignaalKanaal);
  $: outputPairSel = computeOutputPair(divisionOutputChannels, organInfo);
  function computeOutputPair(chmap, oi) {
    const divs = oi?.divisions || [];
    if (!divs.length) return '0';
    let first = null;
    for (const d of divs) {
      const c = Array.isArray(chmap[d.name]) && chmap[d.name].length ? chmap[d.name] : [0, 1];
      const key = c.join(',');
      if (first === null) first = key;
      else if (first !== key) return 'custom';
    }
    const arr = first.split(',').map(Number);
    if (arr.length === 2 && arr[1] === arr[0] + 1 && arr[0] % 2 === 0) return String(arr[0] / 2);
    return 'custom';
  }
  function setOutputPair(v) {
    if (v === 'custom') return;
    const pair = Number(v);
    const list = [pair * 2, pair * 2 + 1];
    const divs = organInfo?.divisions || [];
    for (const d of divs) divisionOutputChannels[d.name] = list.slice();
    divisionOutputChannels = divisionOutputChannels;
    Promise.all(divs.map(d => invoke('set_division_output_channels', { division: d.name, channels: list })))
      .then(() => dispatch('divisionChannelsChanged'))
      .catch(() => {});
  }

  // Polyfonie-kap en stereo-samples (globale audio-voorkeuren; waarde via get_status).
  // Tot 32.768, gelijk aan het hoogste dat andere software noemt. Wat een pc
  // écht haalt bepaalt de rekentijd, niet dit getal: gemeten kost elke stem
  // ongeveer 0,10 % van de buffertijd, dus ligt de grens op één rekenkern rond
  // de 770 stemmen. De belastingsmeter eronder toont dat.
  // Rekenkernen voor de mengloop (0.7.49). De app kiest bij de eerste start
  // zelf; hier is het te zien en bij te stellen.
  let mixCores = { cores: 1, physical: 1, max: 8, recommended: 1 };
  async function haalMixCores() {
    try { mixCores = await invoke('get_mix_cores'); } catch (e) {}
  }
  $: if (activeView === 'algemene-instellingen' && audioStatusKey) haalMixCores();
  async function zetMixCores(n) {
    try {
      await invoke('set_mix_cores', { cores: Number(n) });
      await haalMixCores();
      refreshAudioStatus();
    } catch (e) { console.error('Rekenkernen zetten mislukt:', e); }
  }
  // Realtime-prioriteit voor de mengwerkers (D2): aan/uit en wat het
  // besturingssysteem ervan terechtbracht (mixCores.realtime).
  const RT_KLASSE_NAMEN = {
    mmcss_pro_audio: 'MMCSS Pro Audio',
    tijdkritiek: 'TIME_CRITICAL',
    sched_fifo: 'SCHED_FIFO',
    time_constraint: 'time-constraint',
  };
  async function zetRealtime(on) {
    try {
      mixCores = await invoke('set_realtime_prioriteit', { on });
      refreshAudioStatus();
    } catch (e) { console.error('Realtime-prioriteit zetten mislukt:', e); }
  }
  // Geheugenplafond volgt het vrije geheugen (F1): stand en plafonds uit
  // `get_geheugen`, vernieuwd bij het openen van de instellingen.
  let geheugen = null;
  async function haalGeheugen() {
    try { geheugen = await invoke('get_geheugen'); } catch (e) {}
  }
  $: if (activeView === 'algemene-instellingen' && audioStatusKey) haalGeheugen();
  async function zetGeheugenVolgtVrij(on) {
    try {
      geheugen = await invoke('set_geheugen_volgt_vrij', { on });
    } catch (e) { console.error('Geheugenplafond zetten mislukt:', e); }
  }
  // Welk deel van de rendertijd is stemwerk? Dat is het deel dat over de
  // kernen verdeeld wordt; de rest (wind, tremulant, galm, EQ, limiter) blijft
  // op één kern en is in de praktijk een paar procent.
  $: stemwerkAandeel = (() => {
    const stemwerk = audioStatus?.mix_voice_load;
    const totaal = audioStatus?.render_load || 0;
    // Onder een paar procent belasting (stil orgel) zegt de verhouding niets.
    if (stemwerk == null || totaal < 0.05) return null;
    return Math.round((stemwerk / totaal) * 100);
  })();

  const POLYPHONY_CHOICES = [512, 1024, 1536, 2048, 3072, 4096, 8192, 16384, 32768];
  async function setPolyphony(v) {
    try { await invoke('set_polyphony', { voices: Number(v) }); } catch (e) { console.error(e); }
    refreshAudioStatus();
  }
  let stereoReloadHint = false;
  async function setStereoSamples(on) {
    try { await invoke('set_stereo_samples', { on }); stereoReloadHint = true; } catch (e) { console.error(e); }
    refreshAudioStatus();
  }
  // Gedrag van de set per orgel (E1 niveaus, D3 overgangen, F7 koppelketen):
  // orgels die al instellingen hadden houden het oude gedrag, nieuwe orgels
  // hebben het standaard aan. De importers lezen het bij het laden.
  let orgelVlaggen = null;
  let vlaggenOrgelId = null;
  let vlaggenHerladen = false;
  async function haalOrgelVlaggen() {
    try { orgelVlaggen = await invoke('get_orgel_vlaggen'); } catch (e) { orgelVlaggen = null; }
  }
  $: if (organInfo?.id && organInfo.id !== vlaggenOrgelId) {
    vlaggenOrgelId = organInfo.id;
    vlaggenHerladen = false;
    haalOrgelVlaggen();
    haalZwelkastVoorstel();
    haalSetCrescendo();
    haalPreloadGeheugen();
  }
  async function zetOrgelVlag(naam, aan) {
    try {
      orgelVlaggen = await invoke('set_orgel_vlag', { naam, aan });
      vlaggenHerladen = true;
    } catch (e) { console.error('Vlag zetten mislukt:', e); }
  }
  // Basmanagement (F6): het laag van de hoofdkanalen naar een subwoofer. Hoort bij de
  // uitgang (algemeen, niet per orgel). De hoofdkanalen zijn alle uitgangen behalve de sub.
  let bas = { aan: false, kruis_hz: 80, sub_uitgang: 3, sub_niveau_db: 0, kruis_min_hz: 30, kruis_max_hz: 250 };
  invoke('get_basmanagement').then(v => { bas = v; }).catch(() => {});
  async function zetBas(wijziging) {
    const n = { ...bas, ...wijziging };
    try {
      bas = await invoke('set_basmanagement', {
        aan: !!n.aan, kruisHz: Number(n.kruis_hz), subUitgang: Math.round(Number(n.sub_uitgang)), subNiveauDb: Number(n.sub_niveau_db),
      });
    } catch (e) { console.error('Basmanagement zetten mislukt:', e); }
  }
  $: basKanalen = Math.max(2, Number(audioStatus?.channels || audioChannelCount || 2));
  // Zwelkast van de set (E5): wat de set per divisie opgeeft, vertaald naar onze
  // instelling (diepte = demping bij dicht, kantelpunt = midden van het filterbereik).
  // Het vinkje past die waarden toe op divisies waarvoor je zelf niets instelde; eigen
  // waarden winnen altijd. Standaard uit, ook voor een nieuw orgel.
  let zwelkastVoorstel = [];
  async function haalZwelkastVoorstel() {
    try { zwelkastVoorstel = await invoke('get_zwelkast_voorstel'); } catch (e) { zwelkastVoorstel = []; }
  }
  // Een divisie "heeft zelf niets ingesteld" als haar waarden nog de vertrouwde
  // beginwaarden zijn (−20 dB, 800 Hz) of ontbreken.
  function zwelkastIsStandaard(div) {
    return (swellMinDb[div] ?? -20) === -20 && (swellFilterCutoff[div] ?? 800) === 800;
  }
  async function pasZwelkastVanSetToe() {
    for (const v of zwelkastVoorstel) {
      if (!zwelkastIsStandaard(v.division)) continue;
      swellMinDb[v.division] = v.min_db;
      swellFilterCutoff[v.division] = v.filter_cutoff;
      await updateSwellConfig(v.division);
    }
    swellMinDb = swellMinDb; swellFilterCutoff = swellFilterCutoff;
  }
  async function zetZwelkastVanSet(aan) {
    await zetOrgelVlag('zwelkast_van_set', aan);
    if (aan) {
      await pasZwelkastVanSetToe();
    } else {
      // Terug naar de vertrouwde beginwaarden voor divisies die nog precies de waarden van de set hebben.
      for (const v of zwelkastVoorstel) {
        if (swellMinDb[v.division] === v.min_db && swellFilterCutoff[v.division] === v.filter_cutoff) {
          swellMinDb[v.division] = -20;
          swellFilterCutoff[v.division] = 800;
          await updateSwellConfig(v.division);
        }
      }
      swellMinDb = swellMinDb; swellFilterCutoff = swellFilterCutoff;
    }
  }
  // Drempel (dBFS) waaronder de staart van een release-opname wordt afgekapt
  // (D7). Algemeen, niet per orgel; werkt bij het opnieuw laden van het orgel.
  let staartDrempel = -90;
  invoke('get_staart_drempel').then(v => { staartDrempel = Math.round(Number(v)) || -90; }).catch(() => {});
  async function zetStaartDrempel(waarde) {
    const n = Number(waarde);
    if (!Number.isFinite(n)) return;
    try {
      staartDrempel = Math.round(await invoke('set_staart_drempel', { db: n }));
      vlaggenHerladen = true;
    } catch (e) { console.error('Drempel zetten mislukt:', e); }
  }
  // Startbuffer per opname (0.8.92): hoeveel ms van elke pijpopname vooraf in
  // het geheugen staat. Globale voorkeur; wordt actief bij de volgende load.
  let preloadMs = 2000;
  let preloadReloadHint = false;
  const PRELOAD_KEUZES = [200, 300, 500, 1000, 2000];
  invoke('get_preload_ms').then(v => { preloadMs = Number(v) || 2000; }).catch(() => {});
  // Laden in twee stappen: eerst een seconde van elke opname, dan de rest. Aanzetten kort een lange startbuffer in tot
  // 1 s (daar is het voor); wie al korter zat, houdt zijn keuze.
  let laadTweestap = false;
  invoke('get_laad_tweestap').then(v => { laadTweestap = !!v; }).catch(() => {});
  async function zetLaadTweestap(aan) {
    try {
      laadTweestap = await invoke('set_laad_tweestap', { aan });
      if (laadTweestap && preloadMs > 1000) await setPreloadMs(1000);
    } catch (e) { console.error(e); }
  }
  // Samples in het geheugen (C2): 0 = 32-bit zoals vroeger, 1 = 16-bit compact (standaard), 2 = ook 24-bit.
  let sampleOpslag = 1;
  let sampleOpslagHint = false;
  invoke('get_sample_opslag').then(v => { sampleOpslag = Number(v); }).catch(() => {});
  async function zetSampleOpslag(v) {
    try { sampleOpslag = await invoke('set_sample_opslag', { opslag: Number(v) }); sampleOpslagHint = true; } catch (e) { console.error(e); }
  }
  // Schijfcache van gedecodeerde samples (C2 fase 2): aan/uit, maximum, grootte en Cache legen.
  let schijfcache = { aan: true, max_gb: 20, bytes: 0, bestanden: 0, map: '' };
  const SCHIJFCACHE_MAX_KEUZES = [5, 10, 20, 50, 100];
  function laadSchijfcache() { invoke('get_schijfcache').then(v => { schijfcache = v; }).catch(() => {}); }
  laadSchijfcache();
  async function zetSchijfcache(aan, max_gb) {
    try { schijfcache = await invoke('set_schijfcache', { aan, maxGb: Number(max_gb) }); } catch (e) { console.error(e); }
  }
  async function legeSchijfcache() {
    try { schijfcache = await invoke('schijfcache_legen'); } catch (e) { console.error(e); }
  }
  $: schijfcacheGb = (schijfcache.bytes / 1073741824).toFixed(1);
  // Geheugen dat het geladen orgel bij elke keuze vraagt (F2); leeg als er geen schatting is.
  let preloadGeheugen = [];
  async function haalPreloadGeheugen() {
    try { preloadGeheugen = await invoke('get_preload_geheugen', { keuzes: PRELOAD_KEUZES }); } catch (e) { preloadGeheugen = []; }
  }
  // Advies voor de startbuffer uit de gemeten laadtijden (C2 fase 3); elke 15 s bijgewerkt, alleen een voorstel.
  let startbufferAdvies = null;
  async function haalStartbufferAdvies() {
    try { startbufferAdvies = await invoke('get_startbuffer_advies', { keuzes: PRELOAD_KEUZES }); } catch (e) { startbufferAdvies = null; }
  }
  haalStartbufferAdvies();
  setInterval(haalStartbufferAdvies, 15000);
  const msTekst = (ms) => ms >= 1000 ? (ms / 1000) + ' s' : ms + ' ms';
  function formatGeheugen(bytes) {
    if (!bytes) return '';
    const gb = bytes / 1e9;
    if (gb >= 1) return gb.toLocaleString(undefined, { maximumFractionDigits: 1 }) + ' GB';
    return Math.round(bytes / 1e6).toLocaleString() + ' MB';
  }
  async function setPreloadMs(v) {
    try { preloadMs = await invoke('set_preload_ms', { ms: Number(v) }); preloadReloadHint = true; } catch (e) { console.error(e); }
  }

  // Perspectieven en gestapelde ranks (0.7.38): per orgel welke microfoon-
  // posities geladen worden (vraagt herladen) en hun live volume. De backend
  // spiegelt de runtime-staat in organInfo.perspectives, dus de 300 ms-poll
  // zet geen verouderde waarden terug.
  let perspectives = [];
  $: perspectives = organInfo?.perspectives || [];
  let perspReloadHint = false;
  async function setPerspectiveEnabled(name, on) {
    try {
      perspReloadHint = await invoke('set_perspective_enabled', { name, enabled: on });
      perspectives = perspectives.map(p => p.name === name ? { ...p, enabled: on } : p);
      // Autosave via App (refreshMidiMappings → scheduleAutoSave).
      dispatch('refreshMidiMappings');
    } catch (e) { console.error(e); }
  }
  // Alle opnameposities in het geheugen houden: dan is wisselen ogenblikkelijk
  // in plaats van een herlaad. Kost geheugen, dus expliciet aan te zetten.
  let laadAllePosities = false;
  async function haalLaadAllePosities() {
    try { laadAllePosities = await invoke('get_load_all_perspectives'); } catch (e) {}
  }
  $: if (organInfo?.id) haalLaadAllePosities();

  // Luisterpositie-schuif (0.7.95): één schuif die de geladen
  // opnameposities overblendt. 0 = bij het orgel, 1 = achter in de kerk.
  // Wordt per orgel bewaard. De as (de volgorde van posities op de schuif)
  // komt van de backend en is dry → close → front → rear → diffuse → micN.
  let luisterPos = 0;
  let luisterAs = [];
  async function haalLuisterPos() {
    try {
      luisterPos = await invoke('get_listening_position');
      luisterAs = await invoke('get_listening_axis');
    } catch (e) { luisterPos = 0; luisterAs = []; }
  }
  $: if (organInfo?.id) haalLuisterPos();
  let luisterTimer = null;
  function zetLuisterPos(v) {
    luisterPos = Number(v);
    invoke('set_listening_position', { pos: luisterPos }).catch(console.error);
    clearTimeout(luisterTimer);
    luisterTimer = setTimeout(() => dispatch('refreshMidiMappings'), 400);
  }

  // MIDI-leren voor luisterpositie en bijgeluiden (0.7.104).
  let miscCcBindings = []; // [{target, channel, cc}]
  let miscLerenDoel = null; // 'listening_position' | 'background_gain' | null
  async function haalMiscCc() {
    try { miscCcBindings = await invoke('misc_cc_get_bindings'); } catch (e) { miscCcBindings = []; }
  }
  $: if (organInfo?.id) haalMiscCc();
  async function leerMiscCc(doel) {
    if (miscLerenDoel === doel) {
      await invoke('misc_cc_learn_cancel');
      miscLerenDoel = null;
    } else {
      await invoke('misc_cc_learn', { doel });
      miscLerenDoel = doel;
    }
  }
  async function wisMiscCc(doel) {
    await invoke('misc_cc_clear', { doel });
    await haalMiscCc();
  }
  function miscBindingTekst(doel) {
    const b = miscCcBindings.find(x => {
      const naam = x.target === 'ListeningPosition' ? 'listening_position' : 'background_gain';
      return naam === doel;
    });
    return b ? `kanaal ${b.channel + 1} CC${b.cc}` : null;
  }
  // Periodiek de pending CC-wijzigingen oppikken en toepassen.
  let miscPoll = null;
  function startMiscPoll() {
    if (miscPoll) return;
    miscPoll = setInterval(async () => {
      try {
        const p = await invoke('get_and_clear_misc_cc_pending');
        if (p.listening_position !== undefined) {
          luisterPos = p.listening_position;
          await invoke('set_listening_position', { pos: luisterPos });
        }
        if (p.background_gain !== undefined) {
          bgGain = p.background_gain;
          await invoke('set_background_gain', { gainLineair: bgGain });
        }
        // Als er geleerd werd en nu niet meer: haal nieuwe bindings op.
        if (miscLerenDoel) {
          if (!(await invoke('misc_cc_learn_actief'))) {
            miscLerenDoel = null;
            await haalMiscCc();
            dispatch('refreshMidiMappings'); // bewaart de koppeling (autosave in App)
          }
        }
      } catch (e) {}
    }, 150);
  }
  $: if (organInfo?.id) startMiscPoll();

  // Bijgeluiden (0.7.97): motor-knop in de werkbalk + volumeschuif in
  // audio-instellingen. Bijgeluiden-lijst in organInfo zegt of de set er
  // überhaupt heeft; staat die lijst leeg, dan verbergen we alles.
  // Indeling-menu in de werkbalk (0.8.90) + onderwerpnavigatie in de
  // instellingen: springt naar de sectiekop met dat id.
  let indelingOpen = false;
  // Menu links uitlijnen wanneer de knop dicht bij de linkerrand staat (extra
  // scherm): rechts uitgelijnd viel het menu voor de helft buiten het venster.
  let indelingLinks = false;
  // Instellingen als tabbladen (0.8.90): per scherm één onderwerp zichtbaar,
  // "Alles" toont de oude volledige lijst. Keuze per scherm onthouden.
  // "laden" (wat er van de set in het geheugen komt: opnameposities en registers) stond tot en met
  // 0.9.54 onder Klank. Extra schermen tonen die blokken niet en vallen daarom terug op Klank.
  const INST_TABS_ORGEL = ['klank', 'laden', 'crescendo', 'weergave', 'midi', 'alles'];
  const INST_TABS_ALG = ['audio', 'sampleset', 'midi', 'pistons', 'weergave', 'over', 'alles'];
  let instTabOrgel = INST_TABS_ORGEL.includes(localStorage.getItem('jm-orgue-inst-tab-orgel')) ? localStorage.getItem('jm-orgue-inst-tab-orgel') : 'klank';
  let instTabAlg = INST_TABS_ALG.includes(localStorage.getItem('jm-orgue-inst-tab-alg')) ? localStorage.getItem('jm-orgue-inst-tab-alg') : 'audio';
  function zetInstTabOrgel(tab) { instTabOrgel = tab; localStorage.setItem('jm-orgue-inst-tab-orgel', tab); }
  function zetInstTabAlg(tab) { instTabAlg = tab; localStorage.setItem('jm-orgue-inst-tab-alg', tab); }
  $: if (secondary && instTabOrgel === 'laden') instTabOrgel = 'klank';

  // Instelwizard (0.8.90): bij een orgel zonder opgeslagen instellingen
  // (eerste laad) loopt de organist in vijf stappen door MIDI-kanaal per
  // klavier, zwelkasten/crescendo en de uitgangskanalen voor het speaker- en
  // het hoofdtelefoonprofiel. Alles hergebruikt de bestaande inleerflows; de
  // wizard rijgt ze alleen aaneen. Later opnieuw te starten vanuit
  // Orgel-instellingen → Routing. Alleen op het hoofdscherm.
  let wizardOpen = false;
  let wizardStap = 0;
  const WIZARD_STAPPEN = 6;
  // De vlag wordt in de backend pas ná het publiceren van het orgel gezet
  // (restore_organ_settings loopt na loaded_organ_info), dus de eerste
  // poll kan te vroeg zijn: enkele keren opnieuw vragen, tot 3 s na de laad.
  let wizardCheckGen = 0;
  // Pas tonen zodra het orgelscherm écht in beeld is: bij de autoload aan
  // het begin staat de app nog op de bibliotheek, en daar hoort de wizard
  // niet overheen. Zodra de organist het orgel opent, komt hij.
  let wizardPendingFor = null;
  $: wizardOrganId = organInfo?.id ?? null;
  $: if (wizardPendingFor && wizardPendingFor === wizardOrganId && !showOrganBrowser && activeView === 'orgel' && !loading) {
    wizardPendingFor = null;
    if (simpleMode) dispatch('setView', 'basisinstellingen');
    else wizardStart();
    invoke('ui_log', { msg: 'wizard: geopend' }).catch(() => {});
  }
  async function checkSetupWizard(organId) {
    const gen = ++wizardCheckGen;
    wizardPendingFor = null;
    if (secondary || !organId) return;
    for (const wacht of [0, 400, 800, 1500, 3000]) {
      if (wacht) await new Promise(r => setTimeout(r, wacht));
      if (gen !== wizardCheckGen) return;
      try {
        if (await invoke('take_setup_wizard_pending')) {
          if (gen === wizardCheckGen) wizardPendingFor = organId;
          return;
        }
      } catch (e) {}
    }
  }
  $: checkSetupWizard(wizardOrganId);
  async function finishBasicSetup(organId) {
    if (organId && organId === organInfo?.id) {
      wizardPendingFor = null;
      await invoke('set_setup_wizard_done');
      if (organId !== organInfo?.id) return;
      dispatch('persistSettings');
    }
    dispatch('setView', 'orgel');
  }
  function closeBasicSwell(division) {
    if (pedalLearnModal?.kind !== 'zwel' || pedalLearnModal.division !== division) return;
    const pending = pedalLearnModal.step === 1 || pedalLearnModal.step === 2;
    pedalLearnModal = null;
    if (pending) cancelPedalLearn();
  }
  function wizardStart() { wizardStap = 0; wizardOpen = true; }
  function wizardSluit(klaar) {
    wizardOpen = false;
    if (klaar) {
      invoke('set_setup_wizard_done').catch(() => {});
      dispatch('persistSettings');
    }
  }
  $: wizardDivisies = (displayOrgan?.divisions || []).filter(d => !d.__toy_division);
  $: wizardProfielKind = wizardStap === 4 ? 'headphones' : 'speakers';
  function scrollNaar(id) {
    const el = document.getElementById(id);
    if (el) el.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }
  let bgGain = 1.0;
  let motorAan = true;
  // Eigen volumes (0.8.94): [motor, toetsmechaniek, registerklikken], lineair,
  // bovenop bgGain. Zo kan een luide motoropname zachter dan de toetsklikken.
  let mechGains = [1, 1, 1];
  async function haalBijgeluiden() {
    try {
      bgGain = await invoke('get_background_gain');
      motorAan = await invoke('get_blower_active');
      mechGains = await invoke('get_mechanics_gains');
    } catch (e) {}
  }
  let mechTimer = null;
  function zetMechGain(i, v) {
    mechGains[i] = Number(v);
    mechGains = mechGains;
    invoke('set_mechanics_gains', { motor: mechGains[0], keys: mechGains[1], stops: mechGains[2] }).catch(console.error);
    clearTimeout(mechTimer);
    mechTimer = setTimeout(() => dispatch('refreshMidiMappings'), 400);
  }
  const gainDb = (g) => (g > 0.001 ? (20 * Math.log10(g)).toFixed(1) + ' dB' : '−∞');
  $: if (organInfo?.id) haalBijgeluiden();
  let bgTimer = null;
  function zetBgGain(v) {
    bgGain = Number(v);
    invoke('set_background_gain', { gainLineair: bgGain }).catch(console.error);
    clearTimeout(bgTimer);
    bgTimer = setTimeout(() => dispatch('refreshMidiMappings'), 400);
  }
  async function zetMotor(aan) {
    motorAan = aan;
    try {
      await invoke('set_blower_active', { active: aan });
      dispatch('refreshMidiMappings');
      // Alle vensters bijtikken (0.9.11): het hoofdscherm en elk extra scherm
      // houden `motorAan` lokaal, en zonder dit event bleef het andere scherm
      // op zijn oude stand hangen tot de volgende organ-info-ronde.
      const { emit } = await import('@tauri-apps/api/event');
      emit('jm-orgue:blower-changed', { active: aan }).catch(() => {});
    } catch (e) { console.error(e); }
  }
  // Blok tonen bij bijgeluiden óf toetsklikken; het vinkje "Toetsmechaniek"
  // alleen als de set toetsklikken heeft (0.8.1).
  $: heeftToetsklikken = (organInfo?.key_click_count || 0) > 0;
  $: heeftBijgeluiden = (organInfo?.background_sounds?.length || 0) > 0 || heeftToetsklikken;
  $: heeftBlower = (organInfo?.background_sounds || []).some(b => b.kind === 'blower');
  // Speelgoedregisters (0.7.98): aparte lijst zodat de werkbalk per toy een
  // eigen knop kan tonen (Cymbelstern, Vogelsang, Cuculus).
  $: speelgoed = (organInfo?.background_sounds || []).filter(b => b.kind === 'toy');
  let toysAan = {};
  async function haalToys() {
    try { toysAan = await invoke('get_toys_active'); } catch (e) { toysAan = {}; }
  }
  $: if (organInfo?.id) haalToys();
  async function zetToy(naam, aan) {
    toysAan = { ...toysAan, [naam]: aan };
    try {
      await invoke('set_toy_active', { name: naam, active: aan });
      dispatch('refreshMidiMappings');
    } catch (e) { console.error(e); }
  }

  // Toetsmechaniek (0.7.102): aanslag-klik per toets, standaard uit.
  let toetsmechaniekAan = false;
  async function haalToetsmechaniek() {
    try { toetsmechaniekAan = await invoke('get_toetsmechaniek_aan'); } catch (e) {}
  }
  $: if (organInfo?.id) haalToetsmechaniek();
  let toetsmechHerladen = false;
  async function zetToetsmechaniek(aan) {
    toetsmechaniekAan = aan;
    try {
      toetsmechHerladen = await invoke('set_toetsmechaniek_aan', { aan });
      dispatch('refreshMidiMappings');
    } catch (e) { console.error(e); }
  }
  async function zetLaadAllePosities(on) {
    try {
      perspReloadHint = await invoke('set_load_all_perspectives', { enabled: on });
      laadAllePosities = on;
      dispatch('refreshMidiMappings');
    } catch (e) { console.error(e); }
  }

  // Extra koppels (0.7.47): koppels die de app uit de divisie-indeling kan
  // afleiden maar die de sampleset zelf niet levert. Bijschakelen werkt
  // ogenblikkelijk, zonder het orgel opnieuw te laden.
  let extraKoppelOpties = [];
  async function haalExtraKoppels() {
    try { extraKoppelOpties = await invoke('get_extra_coupler_options'); } catch (e) { extraKoppelOpties = []; }
  }
  $: if (organInfo?.id) haalExtraKoppels();
  async function zetExtraKoppel(id, aan) {
    const ids = extraKoppelOpties.filter(k => (k.id === id ? aan : k.active)).map(k => k.id);
    try {
      await invoke('set_extra_couplers', { ids });
      await haalExtraKoppels();
      // Bijgeschakeld = meteen op de koppelbalk (0.9.12): zonder dit stond
      // zo'n koppel wel in de lijst, maar bleef hij onzichtbaar tot je hem
      // ook nog onder "koppels zichtbaar" aanzette.
      if (aan && visibleCouplers[id] !== true) {
        visibleCouplers[id] = true;
        visibleCouplers = visibleCouplers;
        localStorage.setItem(organUiKey('jm-orgue-visible-couplers'), JSON.stringify(visibleCouplers));
        publishRemoteLayout();
      }
      dispatch('refreshMidiMappings');
    } catch (e) { console.error('Extra koppel zetten mislukt:', e); }
  }

  // Eigen koppel bewaard of verwijderd: een nieuw koppel staat meteen op de koppelbalk, en de
  // orgelinstellingen worden bewaard (refreshMidiMappings → autosave in App).
  function eigenKoppelGewijzigd(e) {
    const { id, added } = e.detail;
    if (added && visibleCouplers[id] !== true) {
      visibleCouplers[id] = true;
      visibleCouplers = visibleCouplers;
      localStorage.setItem(organUiKey('jm-orgue-visible-couplers'), JSON.stringify(visibleCouplers));
      publishRemoteLayout();
    }
    dispatch('refreshMidiMappings');
  }

  // Doorlopend klavier: toetsen buiten het opgenomen bereik spelen de pijp een
  // octaaf hoger of lager in plaats van te zwijgen.
  let doorlopendKlavier = false;
  async function haalDoorlopendKlavier() {
    try { doorlopendKlavier = await invoke('get_continuous_keyboard'); } catch (e) {}
  }
  $: if (organInfo?.id) haalDoorlopendKlavier();
  async function zetDoorlopendKlavier(aan) {
    try {
      await invoke('set_continuous_keyboard', { enabled: aan });
      doorlopendKlavier = aan;
      dispatch('refreshMidiMappings');
    } catch (e) { console.error('Doorlopend klavier zetten mislukt:', e); }
  }

  let perspGainTimer = null;
  // 0.8.98 (Piotr-feedback): kleine mixer bij de perspectief-knoppen in de werkbalk
  let perspMixerOpen = false;
  function setPerspectiveGain(name, v) {
    const gainDb = Number(v);
    perspectives = perspectives.map(p => p.name === name ? { ...p, gain_db: gainDb } : p);
    invoke('set_perspective_gain', { name, gainDb }).catch(console.error);
    clearTimeout(perspGainTimer);
    perspGainTimer = setTimeout(() => dispatch('refreshMidiMappings'), 400);
  }
  // Registers niet laden (F2): per orgel registers overslaan bij het laden. De lijst komt uit de backend (alle
  // echte registers met hun geheugen, ook de weggelaten); `registerUit` is de keuze in het scherm, `registerUitBewaard`
  // wat er nu echt is weggelaten. Pas na "Toepassen en herladen" gaat de keuze in.
  let registerLijst = [];
  let registerUit = new Set();
  let registerUitBewaard = new Set();
  let registerSig = '';
  async function haalRegisterLijst() {
    let l = [];
    try { l = await invoke('get_register_geheugen'); } catch (e) { l = []; }
    if (!Array.isArray(l)) l = [];
    const nu = new Set(l.filter(r => r.uitgesloten).map(r => r.id));
    const sig = [...nu].sort().join(',') + '|' + l.length;
    registerLijst = l;
    // Een nieuwe lading met een andere weglating zet de keuze terug; anders blijft wat je nu aan het kiezen bent.
    if (sig !== registerSig) { registerSig = sig; registerUit = new Set(nu); }
    registerUitBewaard = nu;
  }
  function zetRegisterUit(id, uit) {
    const n = new Set(registerUit);
    if (uit) n.add(id); else n.delete(id);
    registerUit = n;
  }
  async function pasRegisterKeuzeToe() {
    try {
      await invoke('set_niet_geladen_registers', { ids: [...registerUit] });
      reloadCurrentOrgan();
    } catch (e) { console.error('Registerkeuze toepassen mislukt:', e); }
  }
  $: registerGewijzigd = registerUit.size !== registerUitBewaard.size || [...registerUit].some(i => !registerUitBewaard.has(i));
  $: registerGroepen = (() => {
    const g = new Map();
    for (const r of registerLijst) { if (!g.has(r.divisie)) g.set(r.divisie, []); g.get(r.divisie).push(r); }
    return [...g.entries()];
  })();
  $: registerTotaalAlles = registerLijst.reduce((s, r) => s + r.bytes, 0);
  $: registerTotaalKeuze = registerLijst.filter(r => !registerUit.has(r.id)).reduce((s, r) => s + r.bytes, 0);
  $: registerTotaalNu = registerLijst.filter(r => !registerUitBewaard.has(r.id)).reduce((s, r) => s + r.bytes, 0);
  // De lijst opnieuw ophalen bij een andere lading (orgel, aantal registers of aangezette opnameposities).
  $: registerStempel = organInfo?.id
    ? organInfo.id + ':' + (organInfo.divisions || []).reduce((s, d) => s + (d.stops?.length || 0), 0) + ':' + (organInfo.perspectives || []).map(p => (p.enabled ? 1 : 0)).join('')
    : '';
  let laatsteRegisterStempel = '';
  $: if (registerStempel && registerStempel !== laatsteRegisterStempel) { laatsteRegisterStempel = registerStempel; haalRegisterLijst(); }

  function reloadCurrentOrgan() {
    const id = organInfo?.id;
    if (!id) return;
    perspReloadHint = false;
    dispatch(orgelSoort(id) === 'organ' ? 'loadOrgan' : 'scanFolder', id);
  }
  // Een orgelbestand of een map met samples.
  function orgelSoort(id) {
    return /(\.jmorgan|\.organ|_hauptwerk_xml)$/i.test(id) ? 'organ' : 'folder';
  }
  function isChannelSelected(div, ch) { return getDivisionChannels(div).includes(ch); }

  // Audio-uitgangen per bijgeluid-soort (0.8.82): 0=motor, 1=omgevingsruis,
  // 2=effectregisters, 3=tremulantruis. Standaard [0,1] = front L/R.
  // Op surround-opstellingen waar de divisies naar 3+4 of 5+6 gaan, kon
  // de organist bijgeluiden en effectregisters niet horen — ze gingen hard
  // naar 0/1. Deze schakels worden per orgel opgeslagen.
  let backgroundChannels = [[0,1],[0,1],[0,1],[0,1]];
  async function haalBackgroundChannels() {
    try {
      const arr = await invoke('get_background_channels');
      if (Array.isArray(arr) && arr.length === 4) {
        backgroundChannels = arr.map(x => Array.isArray(x) && x.length ? x : [0, 1]);
      }
    } catch (e) {}
  }
  $: if (organInfo?.id) haalBackgroundChannels();
  function isBgChannelSelected(kind, ch) { return (backgroundChannels[kind] || [0,1]).includes(ch); }
  function toggleBgChannel(kind, ch) {
    let list = (backgroundChannels[kind] || [0,1]).slice();
    if (list.includes(ch)) list = list.filter(x => x !== ch);
    else { list.push(ch); list.sort((a, b) => a - b); }
    if (list.length === 0) list = [0, 1];
    backgroundChannels[kind] = list;
    backgroundChannels = backgroundChannels;
    invoke('set_background_channels', { kind, channels: list })
      .then(() => dispatch('refreshMidiMappings'))
      .catch((e) => console.error('set_background_channels:', e));
  }
  $: heeftAmbient = (organInfo?.background_sounds || []).some(b => b.kind === 'ambient');
  // Registerklikken spelen als one-shot met de routing van Omgevingsruis.
  $: heeftRegisterKlikken = (organInfo?.stop_click_count || 0) > 0;
  $: heeftToys = (organInfo?.background_sounds || []).some(b => b.kind === 'toy');
  $: heeftTremulantNoise = (organInfo?.background_sounds || []).some(b => b.kind === 'tremulant_noise');

  // Globale toonhoogte-correctie in cents (0.8.84): voor samplesets met een
  // afwijkende base-pitch die niet in de ODF staat (Landau-demo klinkt vals
  // zonder correctie). -200..+200 cent; nul = geen correctie. Per orgel.
  let pitchOffsetCents = 0;
  async function haalPitchOffset() {
    try { pitchOffsetCents = await invoke('get_pitch_offset_cents') ?? 0; } catch (e) {}
  }
  $: if (organInfo?.id) haalPitchOffset();

  // Automatisch bijstemmen (0.8.85): standaard aan. Zet de retune-tabel aan
  // los van het temperament, zodat samplesets zonder expliciete pitch-info in
  // de ODF (Landau-demo, en vele vrije demo-sets) toch gelijkzwevend klinken.
  // De vorige versie had retune standaard uit, waardoor zulke sets op bestands-
  // toon gingen en overal vals waren. De oude "Origineel-stemming" blijft
  // bereikbaar door dit vinkje uit te zetten.
  let autoRetune = true;
  async function haalAutoRetune() {
    try { autoRetune = await invoke('get_auto_retune'); } catch (e) {}
  }
  $: if (organInfo?.id) haalAutoRetune();
  function zetAutoRetune(aan) {
    autoRetune = aan;
    invoke('set_auto_retune', { on: aan }).catch(console.error);
  }
  // Nagalm inkorten: de uitklank van een losgelaten pijp dooft binnen deze tijd uit. 0 = uit. Per orgel.
  let uitklankMs = 0;
  async function haalUitklank() {
    try { uitklankMs = await invoke('get_uitklank_ms') ?? 0; } catch (e) {}
  }
  $: if (organInfo?.id) haalUitklank();
  let uitklankTimer = null;
  function zetUitklank(tienden) {
    const ms = Math.round(Number(tienden) * 100);
    uitklankMs = ms > 0 && ms < 200 ? 200 : ms;
    clearTimeout(uitklankTimer);
    uitklankTimer = setTimeout(async () => {
      try { uitklankMs = await invoke('set_uitklank_ms', { ms: uitklankMs }); } catch (e) { console.error(e); }
      dispatch('refreshMidiMappings');     // bewaart de orgelinstellingen (autosave in App)
    }, 150);
  }
  let pitchOffsetTimer = null;
  function zetPitchOffset(v) {
    pitchOffsetCents = Number(v);
    clearTimeout(pitchOffsetTimer);
    pitchOffsetTimer = setTimeout(() => {
      invoke('set_pitch_offset_cents', { cents: pitchOffsetCents }).catch(console.error);
    }, 60);
    meldKlank();
  }
  async function saveDivisionOutputs(division, channels) {
    if (routingWritePending || audioProfileSwitching || !organInfo?.id) return;
    const context = routingContext;
    const organId = organInfo.id;
    const profile = audioProfiles?.active ?? null;
    routingWritePending = true;
    try {
      routingWrite = invoke('set_division_output_channels', { division, channels, expectedOrganId: organId });
      await routingWrite;
      if (context !== routingContext || audioProfileSwitching) return;
      divisionOutputChannels = { ...divisionOutputChannels, [division]: channels };
      dispatch('divisionChannelsChanged', { organId, profile, division, channels });
    } finally { routingWrite = null; routingWritePending = false; }
  }
  function toggleDivisionChannel(div, ch) {
    let list = getDivisionChannels(div).slice();
    if (list.includes(ch)) list = list.filter(x => x !== ch);
    else { list.push(ch); list.sort((a, b) => a - b); }
    saveDivisionOutputs(div, list).catch(e => console.error('Klavieruitgangen instellen mislukt:', e));
  }

  function getDivisionCcis(div) { return divisionCcis[div] === true; }
  function toggleDivisionCcis(div) {
    const v = !getDivisionCcis(div);
    divisionCcis[div] = v;
    divisionCcis = divisionCcis;
    invoke('set_division_ccis', { division: div, enabled: v }).catch(() => {});
  }
  function applyCcisSpread() {
    invoke('set_ccis_spread', { strength: ccisStrength / 100, falloff: ccisFalloff / 100, swap: ccisSwap }).catch(() => {});
  }
  // (Toepassen + laden bij orgelwissel gebeurt in loadAudioSettingsForOrgan via
  //  apply_saved_output_channels + get_division_output_channels/get_division_ccis/get_ccis_spread.)

  // Bluetooth LE MIDI state
  let bleDevices = [];
  let bleScanning = false;
  let bleScanComplete = false;
  let bleMessageCount = 0;
  let bleCountInterval = null;

  onMount(() => {
    loadDeviceChannels();
    return () => { if (bleCountInterval) clearInterval(bleCountInterval); };
  });

  // Per-apparaat kanaaltoewijzing laden/opslaan (0.9.26).
  async function loadDeviceChannels() {
    try { deviceChannels = (await invoke('get_midi_device_channels')) || {}; } catch (e) {}
  }
  async function setDeviceChannel(name, value) {
    if (value === '' || value === null || value === undefined) {
      delete deviceChannels[name];
    } else {
      deviceChannels[name] = Number(value);
    }
    deviceChannels = deviceChannels; // reactiviteit
    try { await invoke('set_midi_device_channels', { channels: deviceChannels }); }
    catch (e) { console.error('set_midi_device_channels', e); }
  }

  // BLE-teller alleen pollen wanneer de Algemene Instellingen (met de
  // Bluetooth-sectie) zichtbaar zijn — elders is de waarde onzichtbaar.
  $: {
    if (activeView === 'algemene-instellingen' && !bleCountInterval) {
      bleCountInterval = setInterval(async () => {
        try {
          bleMessageCount = await invoke('get_ble_midi_count');
        } catch (e) {}
      }, 250);
    } else if (activeView !== 'algemene-instellingen' && bleCountInterval) {
      clearInterval(bleCountInterval);
      bleCountInterval = null;
    }
  }

  async function scanBleMidi() {
    bleScanning = true;
    bleScanComplete = false;
    try {
      const devices = await invoke('scan_ble_midi');
      bleDevices = devices;
      bleScanComplete = true;
    } catch (e) {
      console.error('BLE scan failed:', e);
      alert(tx('midi.bluetooth_scan_failed').replace('{error}', String(e)));
    }
    bleScanning = false;
  }

  async function toggleBleDevice(device) {
    try {
      if (device.connected) {
        await invoke('disconnect_ble_midi', { deviceId: device.id });
      } else {
        await invoke('connect_ble_midi', { deviceId: device.id });
      }
      // Refresh list
      const connected = await invoke('get_connected_ble_midi');
      const connectedIds = new Set(connected.map(c => c[0]));
      bleDevices = bleDevices.map(d => ({ ...d, connected: connectedIds.has(d.id) }));
    } catch (e) {
      console.error('BLE toggle failed:', e);
      alert(tx('midi.bluetooth_connect_failed').replace('{error}', String(e)));
    }
  }

  // Tremulant state per division.
  //  - tremLfoEnabled: "tremulant beschikbaar op dit klavier" (ingesteld in
  //    Instellingen, persistent). Bepaalt of er een Tremulant-register verschijnt.
  //  - tremActive: live aan/uit (bediend via het Tremulant-register; niet persistent,
  //    start uit na laden — net als koppels).
  //  - rate/ampDepth/pitchDepth: LFO-parameters (persistent).
  // tremLfoEnabled/Rate/AmpDepth/PitchDepth worden per orgel in de backend bewaard en in
  // loadAudioSettingsForOrgan() geladen — niet meer in een globale localStorage-key.
  let tremLfoEnabled = {};
  let tremActive = {};
  let tremLfoRate = {};
  let tremLfoAmpDepth = {};
  let tremLfoPitchDepth = {};

  function getTremEnabled(div) { return tremLfoEnabled[div] === true; }
  function getTremActive(div) { return tremActive[div] === true; }
  function getTremRate(div) { return tremLfoRate[div] ?? 6.0; }
  function getTremAmpDepth(div) { return tremLfoAmpDepth[div] ?? 10; }
  function getTremPitchDepth(div) { return tremLfoPitchDepth[div] ?? 15; }

  // Toon een Tremulant-register als de divisie tremulant-samples heeft óf als
  // LFO-tremulant voor dit klavier is ingeschakeld in de instellingen.
  function tremAvailable(division) {
    return division.stops.some(s => s.has_tremulant) || getTremEnabled(division.name);
  }

  function persistTrem() {
    // Per orgel opslaan in de backend (per divisie). De live aan/uit-stand (tremActive)
    // wordt NIET bewaard. amp/pitch in UI-eenheden — set_tremulant_lfo doet de /100 voor audio.
    for (const div of Object.keys(tremLfoEnabled)) {
      invoke('persist_tremulant_config', {
        division: div,
        enabled: tremLfoEnabled[div] === true,
        rate: tremLfoRate[div] ?? 6.0,
        ampDepth: tremLfoAmpDepth[div] ?? 10,
        pitchDepth: tremLfoPitchDepth[div] ?? 15,
      }).catch(() => {});
    }
  }

  // Bij het laden van een orgel: maak de LFO-tremulant standaard beschikbaar voor
  // divisies die in de bron (ODF) een tremulant hebben (DivisionDto.has_tremulant),
  // tenzij de gebruiker hier al een keuze voor maakte. Zo "mist" een geïmporteerd
  // orgel zijn tremulant niet meer.
  // (Auditbevinding 46: de reactive die hier has_tremulant-defaults zette is
  // verwijderd — hij draaide bij een orgelwissel met de stale map van het
  // vórige orgel en persisteerde die. Dezelfde defaulting gebeurt al in
  // loadAudioSettingsForOrgan, ná het resetten van de maps.)

  // Zet de tremulant live aan/uit voor een divisie (vanuit het register of MIDI).
  // Stuurt sample-tremulant (als de divisie trem-samples heeft) én LFO-synthese
  // (als die is ingeschakeld) aan/uit.
  async function setTremActive(division, val) {
    tremActive[division.name] = val;
    tremActive = tremActive;
    if (division.stops.some(s => s.has_tremulant)) {
      dispatch('setTremulant', { division: division.name, active: val });
    }
    // Alle vensters bijtikken (0.9.11): het hoofdscherm en elk extra scherm
    // houden `tremActive` lokaal, dus zonder dit event bleef de tremulant-
    // knop op het andere scherm hangen op zijn oude stand.
    try {
      const { emit } = await import('@tauri-apps/api/event');
      emit('jm-orgue:tremulant-changed', { division: division.name, active: val }).catch(() => {});
    } catch (e) {}
    // Bij UITzetten altijd het stop-commando sturen, ook als de beschikbaarheid
    // net is uitgezet (anders blijft de LFO-tremulant in de backend doorlopen).
    // Bij AANzetten alleen als de tremulant beschikbaar is.
    if (getTremEnabled(division.name) || !val) {
      try {
        await invoke('set_tremulant_lfo', {
          division: division.name,
          active: val,
          rate: getTremRate(division.name),
          ampDepth: getTremAmpDepth(division.name) / 100.0,
          pitchDepth: getTremPitchDepth(division.name),
        });
      } catch (e) {
        console.error('Failed to set tremulant LFO:', e);
      }
    }
  }

  // Schakel LFO-tremulant beschikbaarheid in/uit (Instellingen). Bij uitzetten
  // ook de live tremulant stoppen.
  function setTremEnabled(division, val) {
    tremLfoEnabled[division.name] = val;
    tremLfoEnabled = tremLfoEnabled;
    persistTrem();
    if (!val && getTremActive(division.name)) {
      setTremActive(division, false);
    }
  }

  // Live bijwerken van LFO-parameters (sliders in Instellingen).
  async function updateTremLfoParams(divisionName) {
    persistTrem();
    if (getTremActive(divisionName)) {
      try {
        await invoke('set_tremulant_lfo', {
          division: divisionName,
          active: true,
          rate: getTremRate(divisionName),
          ampDepth: getTremAmpDepth(divisionName) / 100.0,
          pitchDepth: getTremPitchDepth(divisionName),
        });
      } catch (e) {
        console.error('Failed to update tremulant LFO:', e);
      }
    }
  }

  // Zwel- en koppel-zichtbaarheid worden per orgel bewaard (organUiKey) en in
  // loadUiPrefsForOrgan() geladen — niet meer in een globale localStorage-key.
  let visibleCouplers = {};

  function isCouplerVisible(couplerId) {
    // Default: hidden — koppels worden niet automatisch getoond bij een nieuw
    // orgel. De gebruiker zet zelf in de instellingen aan welke koppels zichtbaar
    // moeten zijn (visibleCouplers[id] === true).
    return visibleCouplers[couplerId] === true;
  }

  // Koppels op het hoofdscherm: in een eigen balk ('bar', standaard — zoals
  // een echte speeltafel en zoals GrandOrgue/Hauptwerk ze tonen) of als
  // registerknop binnen de divisie ('division', het oude gedrag). Per orgel.
  let couplerPlacement = 'bar';
  function toggleCouplerPlacement() {
    couplerPlacement = couplerPlacement === 'bar' ? 'division' : 'bar';
    localStorage.setItem(organUiKey('jm-orgue-coupler-placement'), couplerPlacement);
    publishRemoteLayout();
  }
  // Speelgoedregisters (0.8.4): in de werkbalk ('toolbar', standaard) of als
  // registerknop in het bovenste werk op het scherm ('division'), zoals de
  // koppels dat kunnen. Per orgel onthouden.
  let toyPlacement = 'toolbar';
  function toggleToyPlacement() {
    toyPlacement = toyPlacement === 'toolbar' ? 'division' : 'toolbar';
    localStorage.setItem(organUiKey('jm-orgue-toy-placement'), toyPlacement);
  }
  // Het werk dat de speelgoedknoppen draagt: het laatste op het scherm (het
  // hoogste manuaal, waar een cimbelster of nachtegaal meestal hoort).
  $: toyDivisionName = selectedDivisions.length > 0 ? selectedDivisions[selectedDivisions.length - 1] : null;
  // Balkgroepen: per klavier (in divisievolgorde) de zichtbare koppels,
  // unison eerst, dan super/sub, dan de rest.
  $: couplerBarGroups = buildCouplerGroups(displayOrgan, visibleCouplers, couplerPlacement, selectedDivisions, stopOrder);

  function buildCouplerGroups(org, vis, placement, schermvolgorde, volgorde) {
    if (placement !== 'bar' || !org?.couplers?.length) return [];
    // De koppelbalk volgt de volgorde waarin de werken op het scherm staan;
    // heb je niets verschoven, dan is dat gewoon de orgelvolgorde.
    const order = (schermvolgorde?.length ? schermvolgorde : (org.divisions || []).map(d => d.name));
    return [...new Set(org.couplers.filter(c => vis[c.id] === true).map(koppelGroep))]
      .sort((a, b) => order.indexOf(a) - order.indexOf(b))
      .map(division => ({ division, couplers: koppelsVanGroep(org.couplers, vis, division, placement, volgorde) }));
  }
  function couplerLabel(c) { return (c.name || '').replace(/\n/g, ' '); }

  function toggleCouplerVisibility(couplerId) {
    visibleCouplers[couplerId] = !isCouplerVisible(couplerId);
    visibleCouplers = visibleCouplers;
    localStorage.setItem(organUiKey('jm-orgue-visible-couplers'), JSON.stringify(visibleCouplers));
    publishRemoteLayout();
  }

  function isSwellEnabled(divisionName) {
    return swellEnabled[divisionName] === true;
  }

  function toggleSwellEnabled(divisionName) {
    swellEnabled[divisionName] = !swellEnabled[divisionName];
    swellEnabled = swellEnabled;
    localStorage.setItem(organUiKey('jm-orgue-swell-enabled'), JSON.stringify(swellEnabled));
    const stashKey = organUiKey('jm-orgue-swell-binding-stash');
    let stash = {};
    try { stash = JSON.parse(localStorage.getItem(stashKey) || '{}'); } catch (e) { stash = {}; }
    if (!swellEnabled[divisionName]) {
      // Vinkje uit: kast open (100 %) en de pedaalkoppeling PARKEREN — niet
      // wissen (uit/aan vergde vroeger opnieuw inleren), maar ook niet actief
      // laten (het pedaal zou een verborgen kast blijven sluiten).
      const b = swellBindings[divisionName];
      if (b) {
        stash[divisionName] = { channel: b.channel, cc_num: b.cc_num, min_val: b.min_val, max_val: b.max_val, invert: !!b.invert };
        localStorage.setItem(stashKey, JSON.stringify(stash));
        invoke('clear_swell_binding', { division: divisionName }).catch(() => {});
        delete swellBindings[divisionName];
        swellBindings = swellBindings;
        // Ook opslaan: zonder autosave kwam de gewiste koppeling bij de
        // volgende load uit .jm-settings.json terug (0.7.44).
        dispatch('refreshMidiMappings');
      }
      setSwellLevel(divisionName, 1.0);
    } else if (stash[divisionName]) {
      // Vinkje aan: geparkeerde koppeling terugzetten (incl. bereik/inversie).
      const b = stash[divisionName];
      const divIdx = Math.max(0, (organInfo?.divisions || []).findIndex(d => d.name === divisionName));
      (async () => {
        try {
          const verdrongen = await invoke('set_swell_binding_manual', { division: divisionName, divisionIndex: divIdx, channel: b.channel, ccNum: b.cc_num });
          if (b.min_val != null && b.max_val != null) await invoke('set_swell_range', { division: divisionName, minVal: b.min_val, maxVal: b.max_val });
          if (b.invert) await invoke('set_swell_invert', { division: divisionName, invert: true });
          showPedalNotice(divisionName, displacedText(verdrongen) && tx('pedal.taken_over').replace('{what}', displacedText(verdrongen)));
        } catch (e) { console.error('Zwelkoppeling terugzetten mislukt:', e); }
        delete stash[divisionName];
        localStorage.setItem(stashKey, JSON.stringify(stash));
        await reloadPedalBindings();
        dispatch('refreshMidiMappings');
      })();
    }
  }

  // Laad per-orgel UI-voorkeuren (zwel/koppel-zichtbaarheid + layout/knopgrootte) en zet de
  // bron-defaults (zwelkast aan voor has_swell-divisies; echte koppels standaard zichtbaar).
  // Vervangt de oude globale localStorage-keys; valt eenmalig terug op de globale waarde (migratie).
  function loadUiPrefsForOrgan() {
    if (!organInfo) return;
    // Zwel-zichtbaarheid
    try { swellEnabled = JSON.parse(readOrganUiPref('jm-orgue-swell-enabled') || '{}'); } catch (e) { swellEnabled = {}; }
    for (const div of (organInfo.divisions || [])) {
      if (div.has_swell && swellEnabled[div.name] === undefined) swellEnabled[div.name] = true;
    }
    swellEnabled = swellEnabled;
    // Alleen het hoofdvenster schrijft de defaults terug (single writer).
    if (!secondary) localStorage.setItem(organUiKey('jm-orgue-swell-enabled'), JSON.stringify(swellEnabled));
    // Koppel-zichtbaarheid
    try { visibleCouplers = JSON.parse(readOrganUiPref('jm-orgue-visible-couplers') || '{}'); } catch (e) { visibleCouplers = {}; }
    for (const c of (organInfo.couplers || [])) {
      // Echte ODF/JM-Rec-koppels én de gegenereerde unison-koppels standaard
      // zichtbaar; super/sub e.d. blijven opt-in (instellingen → koppels).
      if (c.id && (c.id.startsWith('real_coupler_') || c.coupler_type === 'unison') && visibleCouplers[c.id] === undefined) visibleCouplers[c.id] = true;
    }
    visibleCouplers = visibleCouplers;
    if (!secondary) localStorage.setItem(organUiKey('jm-orgue-visible-couplers'), JSON.stringify(visibleCouplers));
    // 0.8.90: standaard bij de registers; alleen een bewuste keuze 'bar' wint.
    couplerPlacement = readOrganUiPref('jm-orgue-coupler-placement') === 'bar' ? 'bar' : 'division';
    toyPlacement = readOrganUiPref('jm-orgue-toy-placement') === 'division' ? 'division' : 'toolbar';
    // Layout (main-layout is exclusief van het hoofdvenster; secundaire
    // vensters laden hun layout per scherm uit de panel-state — zie de
    // divisie-reset-reactive)
    if (!secondary) {
      const ml = readOrganUiPref('jm-orgue-main-layout');
      if (ml === 'horizontal' || ml === 'vertical') mainLayout = ml;
    }
    // Knopmaat (breedte + hoogte): per SCHERM en per orgel. Het hoofdvenster
    // leest zijn per-orgel-sleutels, een extra scherm zijn eigen panel-state.
    // Heeft een extra scherm nog geen eigen maat (eerste keer geopend, of van
    // vóór 0.7.63, toen alle schermen één maat deelden), dan neemt het die van
    // het hoofdscherm over en legt hem meteen vast; daarna staan ze los.
    // Hoort hier en NIET in het divisienamen-$:-blok: deze functie loopt via
    // tick() (zie de orgelwissel), anders komen de ovale knoppen terug.
    const ss = parseInt(readOrganUiPref('jm-orgue-stop-size'), 10);
    const sh = parseInt(readOrganUiPref('jm-orgue-stop-height'), 10);
    // Niets bewaard = 100, niet de breedte van het vorige orgel laten staan.
    const hoofdBreedte = geldigeBreedte(ss) ? ss : 100;
    const hoofdHoogte = geldigeHoogte(sh) ? sh : 56;
    if (secondary) {
      const st = loadPanelState(organInfo.id, panelNumber) || {};
      stopSize = geldigeBreedte(st.stopSize) ? st.stopSize : hoofdBreedte;
      stopHeight = geldigeHoogte(st.stopHeight) ? st.stopHeight : hoofdHoogte;
      if (st.stopSize !== stopSize || st.stopHeight !== stopHeight) bewaarKnopMaat();
    } else {
      stopSize = hoofdBreedte;
      stopHeight = hoofdHoogte;
    }
    // Vorm van de registerknoppen (rechthoekig/rond)
    knobShape = readOrganUiPref('jm-orgue-knob-shape') === 'round' ? 'round' : 'rect';
    // Opties voor Auto-fill van het crescendo (per orgel); Ongedaan maken
    // geldt alleen binnen hetzelfde orgel.
    leesCrescOpties();
    crescVorige = null;
    // Hoofdbalk + statusbalk van het hoofdvenster (in een extra scherm regelt
    // PanelApp dat zelf via zijn panel-state).
    if (!secondary) {
      showMainChrome = readOrganUiPref('jm-orgue-main-chrome') !== '0';
      dispatch('setMainChrome', showMainChrome);
      // Ook hier de werkvolgorde terugzetten: het reset-blok hierboven kijkt
      // naar de divisieNAMEN, en twee orgels kunnen dezelfde namen hebben.
      // Deze functie hangt wél aan organInfo.id, dus hij mist die wissel niet.
      if (displayOrgan) {
        const bewaard = leesDivisieVolgorde();
        selectedDivisions = bewaard.length
          ? pasDivisieVolgordeToe(bewaard)
          : displayOrgan.divisions.map(d => d.name);
      }
    }
  }

  async function pollDivisionVolumes() {
    if (!organInfo) return;
    try {
      const volumes = await invoke('get_division_volumes');
      for (const v of volumes) {
        divisionVolumes[v.division] = v.volume;
      }
      divisionVolumes = divisionVolumes;
    } catch (e) {}
  }

  // ===== Wederzijdse uitsluiting zwelkast ↔ generaal crescendo =====
  // Eén (kanaal, CC) kan maar één functie hebben; de backend dwingt dat af
  // (claim_pedal_cc) en geeft terug wát er is verdrongen. De UI moet daarom na
  // ELKE bindingmutatie BEIDE vakken verversen — anders bleef het andere vak de
  // gewiste koppeling tonen ("ingesteld maar werkt niet").
  async function reloadPedalBindings() {
    await Promise.all([loadSwellBindings(), loadCrescendoBinding()]);
  }
  // Korte, niet-blokkerende melding bij het vak waar de actie plaatsvond.
  // scope = 'crescendo' of de divisienaam.
  let pedalNotice = null;   // { scope, text }
  let pedalNoticeTimer = null;
  function showPedalNotice(scope, text) {
    if (!text) return;
    clearTimeout(pedalNoticeTimer);
    pedalNotice = { scope, text };
    pedalNoticeTimer = setTimeout(() => { pedalNotice = null; }, 8000);
  }
  // Backend-lijst met verdrongen koppelingen → leesbare tekst.
  function displacedText(list) {
    if (!Array.isArray(list) || !list.length) return '';
    return list.map(d => d && d.kind === 'crescendo'
      ? tx('pedal.replaces_crescendo')
      : tx('pedal.replaces_swell').replace('{division}', (d && d.division) || '')).join(', ');
  }

  async function loadSwellBindings() {
    try {
      const bindings = await invoke('get_swell_bindings');
      swellBindings = {};
      for (const b of bindings) {
        swellBindings[b.division] = b;
      }
      swellBindings = swellBindings;
    } catch (e) {}
  }

  // LET OP: in de MARKUP niet via deze helper lezen maar rechtstreeks
  // `divisionVolumes[naam]` — Svelte 4 trackt template-afhankelijkheden op de
  // variabelen die in de expressie zelf staan; via de helper zag het fragment
  // de 100ms-poll-updates niet en stonden de zwel-lampjes/percentage stil
  // terwijl de audio wél reageerde (bug gefixt in 0.7.12).
  function getSwellLevel(divisionName) {
    return divisionVolumes[divisionName] ?? 1.0;
  }

  async function setSwellLevel(divisionName, value) {
    divisionVolumes[divisionName] = value;
    divisionVolumes = divisionVolumes;
    try {
      await invoke('set_division_volume', { division: divisionName, volume: value });
    } catch (e) {
      console.error('Failed to set division volume:', e);
    }
  }

  // Stapsgewijze trede-inleer (zwel + crescendo), zelfde patroon als het
  // klavier-inleren: laagste stand -> groen zodra herkend -> hoogste stand.
  let pedalLearnModal = null; // { kind:'zwel'|'crescendo', division, step:1|2|'klaar'|'fout', first, msg }
  // Flow-token: Annuleren/Opnieuw laat de oude (nog blokkerende) backend-lus
  // niet meer in een nieuwe flow landen — antwoorden van een oude generatie
  // worden genegeerd en de backend-lus wordt expliciet afgebroken.
  let learnGen = 0;
  const MIN_PEDAL_RANGE = 8; // CC-eenheden tussen laagste en hoogste stand

  async function cancelPedalLearn() {
    learnGen++;
    // De finally van de afgebroken flow ziet een andere generatie en laat de
    // learning-vlaggen dus staan — de leerknoppen bleven daardoor disabled en
    // de crescendoknop bleef "inleren…" tonen. Hier expliciet wissen; een
    // direct volgende flow (Opnieuw) zet ze zelf weer.
    learningSwellDivision = null;
    crescendoLearning = false;
    try { await invoke('cancel_pedal_learn'); } catch (e) {}
  }

  async function learnPedalFlow(kind, divisionName = null) {
    if (!midiConnected) {
      alert(tx('midi.connect_first'));
      return;
    }
    const gen = ++learnGen;
    pedalLearnModal = { kind, division: divisionName, step: 1, first: null, msg: '' };
    if (kind === 'zwel') learningSwellDivision = divisionName; else crescendoLearning = true;
    try {
      const first = await invoke('learn_pedal_position', { channel: null, ccNum: null });
      if (gen !== learnGen || !pedalLearnModal) return; // geannuleerd / nieuwe flow
      if (!first) {
        pedalLearnModal = { ...pedalLearnModal, step: 'fout', msg: tx('learn.pedal_timeout_low') };
        return;
      }
      pedalLearnModal = { ...pedalLearnModal, step: 2, first: { channel: first[0], cc: first[1], value: first[2] } };
      const second = await invoke('learn_pedal_position', { channel: first[0], ccNum: first[1] });
      if (gen !== learnGen || !pedalLearnModal) return;
      if (!second) {
        pedalLearnModal = { ...pedalLearnModal, step: 'fout', msg: tx('learn.pedal_timeout_high') };
        return;
      }
      // Bereikcontrole: (vrijwel) gelijke laag/hoog-waarde zou de zwel dicht
      // laten (of de crescendo op 0) — weigeren met 'Opnieuw'.
      if (Math.abs(second[2] - pedalLearnModal.first.value) < MIN_PEDAL_RANGE) {
        pedalLearnModal = { ...pedalLearnModal, step: 'fout', msg: tx('learn.pedal_range_too_small') };
        return;
      }
      let verdrongen = [];
      if (kind === 'zwel') {
        const divisionIndex = swellIndexFor(divisionName);
        verdrongen = await invoke('apply_learned_swell', {
          division: divisionName, divisionIndex,
          channel: first[0], ccNum: first[1],
          lowVal: pedalLearnModal.first.value, highVal: second[2],
        });
      } else {
        verdrongen = await invoke('apply_learned_crescendo', {
          channel: first[0], ccNum: first[1],
          lowVal: pedalLearnModal.first.value, highVal: second[2],
        });
      }
      // Altijd BEIDE vakken: een crescendo-inleer wist de zwelkoppeling op
      // dezelfde CC (en omgekeerd) — zonder deze verversing bleef het andere
      // vak "CC7" tonen terwijl de koppeling backend-zijdig al weg was.
      await reloadPedalBindings();
      if (gen !== learnGen || !pedalLearnModal) return;
      const vervangt = displacedText(verdrongen);
      pedalLearnModal = { ...pedalLearnModal, step: 'klaar',
        msg: tx('learn.pedal_result').replace('{cc}', String(first[1])).replace('{channel}', String(first[0] + 1))
             + (vervangt ? ` — ${tx('pedal.replaces_prefix')} ${vervangt}` : '') };
      dispatch('refreshMidiMappings');
      setTimeout(() => { if (pedalLearnModal && pedalLearnModal.step === 'klaar') pedalLearnModal = null; }, vervangt ? 5000 : 2000);
    } catch (e) {
      if (gen === learnGen && pedalLearnModal) pedalLearnModal = { ...pedalLearnModal, step: 'fout', msg: String(e) };
    } finally {
      if (gen === learnGen) {
        learningSwellDivision = null;
        crescendoLearning = false;
      }
    }
  }

  // Zweltrede-index voor een divisie of een zwelkast uit de akoestische
  // configuratie (0.8.92): kasten tellen vanaf 128 (enclosure:<id> → 128 + slot).
  function swellIndexFor(name) {
    const i = (organInfo?.divisions || []).findIndex(d => d.name === name);
    if (i >= 0) return i;
    const enc = (organInfo?.acoustics?.enclosures || []).find(e => e.swell_name === name);
    return enc ? 128 + enc.slot : 0;
  }

  async function learnSwellPedal(divisionName) {
    learnPedalFlow('zwel', divisionName);
  }

  async function clearSwellBinding(divisionName) {
    try {
      await invoke('clear_swell_binding', { division: divisionName });
      delete swellBindings[divisionName];
      swellBindings = swellBindings;
      await reloadPedalBindings();
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Failed to clear swell binding:', e);
    }
  }

  async function toggleSwellInvert(divisionName, invert) {
    try {
      await invoke('set_swell_invert', { division: divisionName, invert });
      if (swellBindings[divisionName]) {
        swellBindings[divisionName].invert = invert;
        swellBindings = swellBindings;
      }
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Failed to toggle swell invert:', e);
    }
  }

  async function setSwellRangeUI(divisionName, minVal, maxVal) {
    const mn = Math.max(0, Math.min(127, minVal | 0));
    const mx = Math.max(0, Math.min(127, maxVal | 0));
    if (Math.abs(mx - mn) < MIN_PEDAL_RANGE) {
      alert(tx('learn.pedal_range_too_small'));
      await loadSwellBindings(); // invoervelden terug op de geldende waarden
      return;
    }
    try {
      await invoke('set_swell_range', { division: divisionName, minVal: mn, maxVal: mx });
      await loadSwellBindings(); // backend ordent min/max
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Failed to set swell range:', e);
    }
  }

  // ===== Handmatig instellen van pedaal-koppelingen en toetsenbereik =====
  // Het handmatige alternatief voor 'Leer pedaal'/'Leer': kanaal, CC of
  // nootbereik direct intypen. Weergave-kanaal is 1-16; op de kabel 0-15.
  // ccNum mag hier NIET meer stilzwijgend 7 worden: alleen een kanaal kiezen
  // (zonder CC) maakte vroeger een koppeling op CC7 aan — precies het conflict
  // waarin zwel én crescendo op (kanaal, 7) terechtkwamen. Zonder geldige CC
  // gebeurt er nu niets.
  async function setSwellManualUI(divisionName, divIdx, channelDisplay, ccNum) {
    const ch = Math.max(1, Math.min(16, channelDisplay | 0)) - 1;
    if (ccNum == null || isNaN(ccNum)) { showPedalNotice(divisionName, tx('pedal.cc_required')); return; }
    const cc = Math.max(0, Math.min(127, ccNum | 0));
    try {
      const verdrongen = await invoke('set_swell_binding_manual', { division: divisionName, divisionIndex: divIdx, channel: ch, ccNum: cc });
      await reloadPedalBindings();
      const vervangt = displacedText(verdrongen);
      if (vervangt) showPedalNotice(divisionName, tx('pedal.taken_over').replace('{what}', vervangt));
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Handmatige zwelkast-koppeling mislukt:', e);
    }
  }

  async function setCrescendoManualUI(channelDisplay, ccNum) {
    const ch = Math.max(1, Math.min(16, channelDisplay | 0)) - 1;
    if (ccNum == null || isNaN(ccNum)) { showPedalNotice('crescendo', tx('pedal.cc_required')); return; }
    const cc = Math.max(0, Math.min(127, ccNum | 0));
    try {
      const verdrongen = await invoke('set_crescendo_binding_manual', { channel: ch, ccNum: cc });
      await reloadPedalBindings();
      const vervangt = displacedText(verdrongen);
      if (vervangt) showPedalNotice('crescendo', tx('pedal.taken_over').replace('{what}', vervangt));
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Handmatige crescendo-koppeling mislukt:', e);
    }
  }

  async function clearCrescendoBindingUI() {
    try {
      await invoke('clear_crescendo_binding');
      crescendoBinding = null;
      await reloadPedalBindings();
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Crescendo-koppeling wissen mislukt:', e);
    }
  }

  // Kort octaaf (C/E) per klavier. Daarna de koppelingen opnieuw ophalen zodat
  // het vinkje de backend volgt.
  async function setShortOctave(division, enabled) {
    try {
      await invoke('set_short_octave', { division, enabled });
      midiMappings = await invoke('get_midi_mappings');
    } catch (e) { console.error('Kort octaaf zetten mislukt:', e); }
  }

  // Handmatig toetsenbereik (laagste/hoogste MIDI-noot) van een divisie.
  async function setKeyRangeUI(divisionName, first, last) {
    const clamp = (v) => (v == null || isNaN(v)) ? null : Math.max(0, Math.min(127, v | 0));
    try {
      await invoke('set_midi_mapping_range', {
        division: divisionName,
        firstMidiNote: clamp(first),
        lastMidiNote: clamp(last),
      });
      dispatch('refreshMidiMappings');
    } catch (e) {
      console.error('Toetsenbereik instellen mislukt:', e);
    }
  }

  // Volume gewijzigd door de gebruiker (schuif in de instellingen of in de
  // setzerbalk): naar de backend én laten bewaren. Het laden van een orgel
  // stuurt bewaren: false, anders schreef de autosave een half herstelde stand weg.
  function onVolumeChange() {
    dispatch('volumeChange', { db: volume, bewaren: true });
  }
  function onSetzerVolume(db) {
    volume = db;
    onVolumeChange();
  }

  function onReverbChange() {
    dispatch('reverbChange', reverb / 100);
    persistReverbConfig(); // mix maakt deel uit van de per-orgel reverb-config
  }

  async function onTemperamentChange() {
    try {
      const t = temperaments[selectedTemperament];
      // name wordt per orgel opgeslagen zodat de keuze bij herladen hersteld kan worden.
      // retune: alles behalve "Origineel (zoals opgenomen)" hertempert per pijp
      // vanaf de gemeten toonhoogte (GrandOrgue-semantiek).
      await invoke('set_temperament', { noteOffsets: t.cents, fineTune: fineTune, name: t.name, retune: !t.original });
      meldKlank();
    } catch (e) {
      console.error('Failed to set temperament:', e);
    }
  }

  // Laad per-orgel audio-instellingen (master volume + temperament-keuze + fijnstemming) uit
  // de backend (.jm-settings.json) en pas ze toe. Vervangt de oude globale/runtime-bron zodat
  // deze instellingen niet meer tussen orgels lekken en na herstart bewaard blijven.
  // Wordt 1x per echte orgelwissel aangeroepen (zie reactive op organInfo.id).
  // pushToBackend=false (secundaire vensters): alleen de UI-state uit de
  // backend-spiegel laden, GEEN set_*-commando's sturen — het hoofdvenster
  // heeft de instellingen al toegepast; een tweede push zou dubbel verkeer,
  // gewiste galmstaarten en teruggedraaide keuzes geven.
  async function loadAudioSettingsForOrgan(pushToBackend = true) {
    // Stale-guard: bij een snelle orgelwissel kan een OUDE run van deze
    // functie nog lopen; zonder guard pushte die instellingen van orgel A in
    // de mirrors/audio van orgel B (auditbevinding 47).
    const myOrgan = organInfo?.id;
    const myLoadEpoch = organLoadEpoch;
    const myAudioEpoch = audioEpoch;
    const isCurrent = () => organInfo?.id === myOrgan
      && organLoadEpoch === myLoadEpoch && audioEpoch === myAudioEpoch;
    const doeHerstel = bewaakOrgelHerstel(isCurrent);
    const invokeVoorHerstel = (...args) => doeHerstel(() => invoke(...args));
    try {
      if (pushToBackend) await invokeVoorHerstel('apply_saved_wind_groups');
      const s = await invokeVoorHerstel('get_organ_settings');
      if (!isCurrent()) return;
      // Indeling van de afstandsbediening (0.7.39): welke onderdelen en welke
      // divisies het externe scherm toont. De rest van de indeling (zichtbare
      // koppels, koppelplaatsing, registervolgorde, knopvorm) komt uit de
      // UI-voorkeuren van dit orgel en wordt hieronder meegepubliceerd.
      const rl = (s && s.remote_layout) ? s.remote_layout : null;
      remoteParts = {
        couplers: rl ? rl.show_couplers !== false : true,
        tremulant: rl ? rl.show_tremulant !== false : true,
        setzer: rl ? rl.show_setzer !== false : true,
        volume: rl ? rl.show_volume !== false : true,
        panic: rl ? rl.show_panic !== false : true,
      };
      remoteDivisions = {};
      if (rl && Array.isArray(rl.divisions) && rl.divisions.length > 0) {
        for (const d of (organInfo?.divisions || [])) remoteDivisions[d.name] = rl.divisions.includes(d.name);
        // Bewaarde lijst die geen enkele huidige divisie noemt (orgel gewijzigd):
        // alles tonen in plaats van een leeg extern scherm.
        if (!Object.values(remoteDivisions).some(Boolean)) remoteDivisions = {};
      }
      lastRemoteLayoutJson = '';
      // Registervolgorde uit het orgelbestand overnemen als dit orgel op deze pc
      // nog geen eigen volgorde heeft (set met .jm-settings.json van een andere
      // pc, of webview-gegevens kwijt). Een lokale volgorde wint altijd, ook een
      // bewust leeggemaakte: dan bestaat de sleutel. Zie lib/registerVolgorde.js.
      try {
        const sleutel = `jm-orgue-stop-order-${organInfo.id || 'default'}`;
        if (rl && localStorage.getItem(sleutel) === null) {
          const expliciet = rl.custom_stop_order;
          const overgenomen = volgordeUitOrgelbestand(rl.stop_order, [...organInfo.divisions, ...koppelDivisies(organInfo.couplers)], expliciet);
          if ((expliciet && typeof expliciet === 'object' && !Array.isArray(expliciet)) || Object.keys(overgenomen).length > 0) {
            // Ook in localStorage: refreshSharedPrefs leest de volgorde daar elke seconde.
            localStorage.setItem(sleutel, JSON.stringify(overgenomen));
            stopOrder = overgenomen;
          }
        }
      } catch (e) { console.warn('registervolgorde overnemen:', e); }
      // Master volume: opgeslagen waarde, anders de ECHTE default (-6 dB) — niet de
      // sliderwaarde van het vorige orgel, anders lekt diens volume dit orgel in
      // én wordt het bij de eerste autosave als instelling van dít orgel bewaard.
      volume = (s && typeof s.master_volume_db === 'number') ? s.master_volume_db : -6;
      if (pushToBackend) dispatch('volumeChange', { db: volume, bewaren: false });
      // Temperament: zoek de opgeslagen stemming terug in de lijst (op naam, anders op cents).
      if (s && s.temperament) {
        const t = s.temperament;
        fineTune = t.fine_tune_cents || 0;
        let idx = -1;
        // Migratie (0.7.38): een bestand van vóór het retune-veld met de oude
        // default "Equal Temperament" (of zonder naam) wordt "Origineel (zoals
        // opgenomen)" — klank ongewijzigd; de naam wijzigt bij de eerstvolgende
        // autosave. Alle andere opgeslagen stemmingen worden op naam gevonden
        // en hertemperen voortaan per pijp (retune = !original).
        const legacy = (t.retune === null || t.retune === undefined);
        if (legacy && (!t.name || t.name === 'Equal Temperament')) {
          idx = 0;
        } else {
          if (t.name) idx = temperaments.findIndex(x => x.name === t.name);
          // Cents-fallback: Origineel (allemaal nullen) uitsluiten, anders
          // matcht elke nul-cents-stemming met onbekende naam index 0.
          if (idx < 0 && Array.isArray(t.custom_cents)) {
            idx = temperaments.findIndex(x => !x.original && Array.isArray(x.cents) && x.cents.length === 12
              && x.cents.every((c, i) => Math.abs(c - t.custom_cents[i]) < 0.01));
          }
        }
        if (idx >= 0) {
          selectedTemperament = idx;
          if (pushToBackend) await invokeVoorHerstel('set_temperament', { noteOffsets: temperaments[idx].cents, fineTune, name: temperaments[idx].name, retune: !temperaments[idx].original });
        } else if (Array.isArray(t.custom_cents)) {
          customCents = [...t.custom_cents];
          // Een stemming die deze pc niet kent (instellingen van een andere pc): ook in de keuzelijst tonen.
          const naam = t.name || 'Aangepast';
          temperaments.push({ name: naam, nameDutch: naam, category: 'custom', cents: [...t.custom_cents] });
          temperaments = temperaments;
          selectedTemperament = temperaments.length - 1;
          if (pushToBackend) await invokeVoorHerstel('set_temperament', { noteOffsets: t.custom_cents, fineTune, name: naam, retune: true });
        }
      } else {
        // Geen opgeslagen stemming → default (Origineel, zoals opgenomen) toepassen i.p.v. die van het vorige orgel.
        selectedTemperament = 0;
        fineTune = 0;
        const t0 = temperaments[0];
        if (pushToBackend) await invokeVoorHerstel('set_temperament', { noteOffsets: t0.cents, fineTune: 0, name: t0.name, retune: false });
      }

      // EQ: nieuw banden-formaat, of migratie vanuit het oude 3-band formaat.
      if (s && s.eq) {
        const e = s.eq;
        eqEnabled = !!e.enabled;
        if (Array.isArray(e.bands) && e.bands.length > 0) {
          eqBands = e.bands.map(b => ({
            enabled: !!b.enabled,
            band_type: b.band_type || 'peak',
            freq: b.freq ?? 1000,
            gain_db: b.gain_db ?? 0,
            bandwidth: b.bandwidth ?? 2.0,
            q: (b.q === null || b.q === undefined) ? null : b.q,
            channel: (b.channel === null || b.channel === undefined) ? null : b.channel,
          }));
        } else {
          // Migratie: oud 3-band formaat → drie vrije banden (Q → octaven).
          const q = Math.max(0.05, e.mid_q ?? 1);
          const bw = (2 / Math.LN2) * Math.asinh(1 / (2 * q));
          eqBands = [
            { enabled: true, band_type: 'lowshelf', freq: e.low_freq ?? 200, gain_db: e.low_gain ?? 0, bandwidth: 1.0, q: null, channel: null },
            { enabled: true, band_type: 'peak', freq: e.mid_freq ?? 1000, gain_db: e.mid_gain ?? 0, bandwidth: bw, q: null, channel: null },
            { enabled: true, band_type: 'highshelf', freq: e.high_freq ?? 4000, gain_db: e.high_gain ?? 0, bandwidth: 1.0, q: null, channel: null },
          ];
        }
        // Voorversterking (0.7.76): ontbreekt in oude bestanden → 0 dB, Auto uit.
        eqPreampAuto = !!e.preamp_auto;
        eqPreampDb = Number(e.preamp_db) || 0;
        eqPreampEffectief = eqPreampDb;
        eqPreampAutoWaarde = eqPreampDb; // neutraal tot updateEq de echte waarde geeft
        eqStrength = Math.max(0, Math.min(100, Number(e.strength ?? 100)));
        if (!Number.isFinite(eqStrength)) eqStrength = 100;
      } else {
        eqEnabled = false;
        eqBands = defaultEqBands();
        eqPreampAuto = true;
        eqPreampDb = 0;
        eqPreampEffectief = 0;
        eqPreampAutoWaarde = 0;
        eqStrength = 100;
      }
      if (pushToBackend) await doeHerstel(updateEq);

      // Reverb: opgeslagen volledige configuratie of default. applyReverbToBackend() past
      // het toe met de afgestemde logica (geen galmstaart wissen tijdens poll).
      if (s && s.reverb) {
        const r = s.reverb;
        reverbType = r.reverb_type || 'algorithmic';
        reverbRt60 = r.rt60 ?? 2.0;
        reverbPreDelay = r.pre_delay_ms ?? 25;
        reverbDamping = r.damping ?? 50;
        reverbRoomSize = r.room_size ?? 80;
        reverb = r.mix ?? 30;
        // Preset: null = "Eigen". Migratie van oude opslag: stond er een vaste
        // preset mét bijgestelde schuiven (dat kon vroeger), dan wordt dat nu
        // "Eigen" zodat de klank van de gebruiker behouden blijft.
        const savedPreset = r.algorithmic_preset;
        if (savedPreset == null || savedPreset < 0 || savedPreset >= reverbPresets.length) {
          reverbPreset = -1;
        } else {
          const p = reverbPresets[savedPreset];
          const matches = Math.abs(reverbRt60 - p.rt60) < 0.05
            && Math.abs(reverbPreDelay - p.preDelay) < 3
            && Math.abs(reverbDamping - p.damping) < 3
            && Math.abs(reverbRoomSize - p.roomSize) < 3;
          reverbPreset = matches ? savedPreset : -1;
        }
        // Eigen IR-bestand: pad herstellen; applyReverbToBackend laadt hem.
        reverbIrPath = r.ir_path || null;
        reverbIrLoaded = !!reverbIrPath;
        reverbIrName = reverbIrPath ? reverbIrPath.split(/[/\\]/).pop() : '';
      } else {
        // Geen opgeslagen galm voor dit orgel. Een sampleset met RELEASE-opnamen
        // heeft de uitklank van de pijp ín de kerk meegenomen: de akoestiek zit
        // dan al in het geluid. Daar bovenop standaard 30% Dorpskerk zetten gaf
        // een troebel dubbel-galm-geluid ("wet-on-wet"). Zo'n set start dus
        // droog; een set zonder release-opnamen houdt de vertrouwde
        // standaardgalm.
        //
        // Tot 0.7.45 keek deze regel naar de BESTANDSNAAM (.organ /
        // .organ_hauptwerk_xml). Dat ging twee kanten op mis: dezelfde natte
        // GrandOrgue-set als sample-MAP geopend kreeg alsnog 30% galm erover,
        // en een droge ODF-set kreeg er juist geen.
        reverbType = 'algorithmic';
        reverbPreset = 1; reverbRt60 = 2.0; reverbPreDelay = 25;
        reverbDamping = 50; reverbRoomSize = 80;
        // Bewust NIET de reactieve `natteSampleset`: die volgt organInfo en kan
        // op dit moment nog de vorige waarde hebben. Hier direct uit de DTO.
        reverb = (organInfo?.release_pipes || 0) > 0 ? 0 : 30;
        reverbIrPath = null; reverbIrLoaded = false; reverbIrName = '';
      }
      // Gezamenlijke galm uit een Orgelbouwer-project: alleen als die in het project nieuw of gewijzigd is.
      if (pushToBackend && organInfo?.id?.toLowerCase().endsWith('.jmorgan')) {
        const ruimte = await invokeVoorHerstel('neem_project_galm');
        if (!isCurrent()) return;
        if (ruimte) {
          reverbType = 'convolution';
          reverb = ruimte.mix;
          reverbIrPath = ruimte.ir_path || null;
          reverbIrLoaded = false;
          reverbIrName = ruimte.ir_path ? ruimte.ir_path.split(/[/\\]/).pop() : '';
          persistReverbConfig();
          dispatch('refreshMidiMappings'); // autosave in App
        }
      }
      if (pushToBackend) await doeHerstel(applyReverbToBackend);

      // ===== Per-divisie DSP (pan, zwel-config, tremulant, wind-groep) per orgel uit backend =====
      // Pan: backend slaat -1..1 op; UI gebruikt -100..100. Push past de audio toe.
      divisionPans = {};
      for (const p of (s?.division_pans || [])) {
        divisionPans[p.division] = Math.round(p.pan * 100);
        if (pushToBackend) invokeVoorHerstel('set_division_pan', { division: p.division, pan: p.pan }).catch(() => {});
      }
      divisionPans = divisionPans;

      // Zwel-config (min-dB + filter): zelfde eenheden als de UI; push past toe.
      swellMinDb = {}; swellFilterCutoff = {};
      for (const sc of (s?.division_swell_configs || [])) {
        swellMinDb[sc.division] = sc.min_db;
        swellFilterCutoff[sc.division] = sc.filter_cutoff;
        if (pushToBackend) invokeVoorHerstel('set_swell_config', { division: sc.division, minDb: sc.min_db, filterCutoff: sc.filter_cutoff }).catch(() => {});
      }
      swellMinDb = swellMinDb; swellFilterCutoff = swellFilterCutoff;
      // Zwelkast van de set (E5): alleen als dit orgel het aan heeft; divisies met eigen waarden blijven.
      if (pushToBackend) {
        try {
          const vl = await invokeVoorHerstel('get_orgel_vlaggen');
          if (vl && vl.zwelkast_van_set) {
            zwelkastVoorstel = await invokeVoorHerstel('get_zwelkast_voorstel');
            await doeHerstel(pasZwelkastVanSetToe);
          }
        } catch (e) { /* geen voorstel: niets te doen */ }
      }
      if (!isCurrent()) return;

      // Tremulant: alleen de UI-maps herstellen (beschikbaar + parameters). De audio-params
      // worden bij het live activeren toegepast. Daarna vullen de has_tremulant-defaults aan.
      tremLfoEnabled = {}; tremLfoRate = {}; tremLfoAmpDepth = {}; tremLfoPitchDepth = {};
      for (const t of (s?.division_tremulants || [])) {
        tremLfoEnabled[t.division] = t.enabled;
        tremLfoRate[t.division] = t.rate;
        tremLfoAmpDepth[t.division] = t.amp_depth;
        tremLfoPitchDepth[t.division] = t.pitch_depth;
      }
      // Bron-default: LFO-tremulant beschikbaar voor has_tremulant-divisies die nog niet bewaard zijn.
      // Uitzondering: een golfvormtremulant (GrandOrgue TremulantType=Wave) heeft
      // echte tremulant-OPNAMEN; daar hoort geen synthetische LFO overheen — ook
      // GrandOrgue moduleert dan niets. Een bewaarde keuze wint altijd.
      for (const div of (organInfo?.divisions || [])) {
        // Nagebootste tremulant (LFO) standaard AAN, maar niet als de set echte
        // tremulant-opnamen heeft: 'wave' (GrandOrgue-golfvormtremulant) én
        // 'samples' (Hauptwerk-"tremmed"-laag, eigen sets met _trem-mappen)
        // klinken dan dubbel — opname én nabootsing over elkaar heen.
        const echteTremOpnamen = div.tremulant_kind === 'wave' || div.tremulant_kind === 'samples';
        if (div.has_tremulant && !echteTremOpnamen && tremLfoEnabled[div.name] === undefined) tremLfoEnabled[div.name] = true;
      }
      tremLfoEnabled = tremLfoEnabled; tremLfoRate = tremLfoRate;
      tremLfoAmpDepth = tremLfoAmpDepth; tremLfoPitchDepth = tremLfoPitchDepth;
      if (pushToBackend) persistTrem();

      // Wind-groep toewijzing (UI) uit backend + aantal groepen + per-groep config.
      try {
        const wg = await invokeVoorHerstel('get_division_wind_groups');
        const n = await invokeVoorHerstel('get_num_wind_groups');
        if (typeof n === 'number' && n >= 1 && n <= 8) numWindGroups = n;
        divisionWindGroups = {};
        if (Array.isArray(wg) && organInfo?.divisions) {
          organInfo.divisions.forEach((d, i) => { if (wg[i] !== undefined) divisionWindGroups[d.name] = wg[i]; });
        }
        divisionWindGroups = divisionWindGroups;
      } catch (e) {}
      windGroupConfig = {};
      for (const w of (s?.wind_group_configs || [])) {
        windGroupConfig[w.group] = {
          enabled: w.enabled, reservoir: w.reservoir_size, damping: w.damping, maxSag: w.max_sag,
          karakter: w.karakter ?? 1, stoot: w.stoot ?? 1.2, kanaal: w.kanaal ?? 0.8,
          doffer: w.doffer ?? 0.7, verschil: w.verschil ?? 1.0, tongwerkApart: w.tongwerk_apart !== false,
        };
      }
      windGroupConfig = windGroupConfig;
      if (pushToBackend) {
        for (const gk of Object.keys(windGroupConfig)) pushWindGroupConfig(parseInt(gk, 10));
      }

      // Output-kanalen + C/Cis: apply_saved past de backend-audio toe; lees daarna voor de UI.
      if (pushToBackend) { try { await invokeVoorHerstel('apply_saved_output_channels'); } catch (e) {} }
      try {
        const chans = await invokeVoorHerstel('get_division_output_channels');
        const ccisArr = await invokeVoorHerstel('get_division_ccis');
        const spread = await invokeVoorHerstel('get_ccis_spread');
        divisionOutputChannels = {}; divisionCcis = {};
        if (organInfo?.divisions) {
          organInfo.divisions.forEach((d, i) => {
            if (Array.isArray(chans?.[i]) && chans[i].length) divisionOutputChannels[d.name] = chans[i];
            if (ccisArr?.[i] === true) divisionCcis[d.name] = true;
          });
        }
        divisionOutputChannels = divisionOutputChannels; divisionCcis = divisionCcis;
        if (Array.isArray(spread)) {
          ccisStrength = Math.round((spread[0] ?? 0.7) * 100);
          ccisFalloff = Math.round((spread[1] ?? 0.6) * 100);
          ccisSwap = !!spread[2];
        }
      } catch (e) {}
    } catch (e) {
      console.error('loadAudioSettingsForOrgan failed:', e);
      throw e;
    }
    // Pas NU (na get_organ_settings) de indeling van de afstandsbediening
    // publiceren: eerder zou de opgeslagen indeling van dit orgel met de
    // defaults overschreven worden. Alleen het hoofdvenster (pushToBackend)
    // en alleen als dit nog de actuele orgel-load is (stale-guard).
    if (pushToBackend && isCurrent()) {
      remoteLayoutReady = true;
      await publishRemoteLayout();
    }
  }

  async function exportSettings() {
    try {
      const { save } = await import('@tauri-apps/plugin-dialog');
      const path = await save({
        filters: [{ name: tx('dialogs.settings_file_filter'), extensions: ['json'] }],
        defaultPath: 'jm-orgue-instellingen.json',
      });
      if (path) {
        // Eerst de stand van nu bewaren: de export leest wat bij het orgel is opgeslagen.
        if (organInfo?.id) await invoke('save_current_organ_settings', leesSetzer(organInfo.id));
        await invoke('export_settings', { path });
      }
    } catch (e) {
      console.error('Export failed:', e);
      window.alert(String(e?.message ?? e));
    }
  }

  async function importSettings() {
    const id = organInfo?.id, epoch = organLoadEpoch;
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const path = await open({
        filters: [{ name: tx('dialogs.settings_file_filter'), extensions: ['json'] }],
        multiple: false,
      });
      if (path) {
        if (!id || organInfo?.id !== id || organLoadEpoch !== epoch) return;
        const { past, bron } = await invoke('check_settings_import', { path });
        if (!past) {
          const vraag = tx(bron ? 'settings.import_other_known' : 'settings.import_other_unknown')
            .replace('{bron}', () => bron).replace('{orgel}', () => organInfo.name);
          const toch = await confirm(vraag, { title: tx('settings.import_other_title'), kind: 'warning',
            okLabel: tx('settings.import_other_ok'), cancelLabel: tx('settings.import_other_cancel') });
          if (!toch || organInfo?.id !== id || organLoadEpoch !== epoch) return;
        }
        if (!(await magConsoleVerlaten())) return;
        const nieuw = await invoke('import_settings', { path, organId: id });
        vervangSetzer(id, { presets: nieuw?.presets, niveaus: nieuw?.preset_niveaus });
        // Een volgorde op deze pc wint bij het laden altijd; zonder die sleutel komt de geïmporteerde door.
        const rl = nieuw?.remote_layout;
        if (rl && (rl.custom_stop_order || rl.stop_order)) localStorage.removeItem(`jm-orgue-stop-order-${id}`);
        // Het orgel draait nog met de oude waarden, en de backend bewaart die niet meer. Opnieuw laden past alles
        // in één keer toe, in alle vensters; dat doet het hoofdvenster, ook als hier een extra scherm staat.
        await emit('jm-orgue:load-organ', { kind: orgelSoort(id), path: id, naImport: true });
      }
    } catch (e) {
      console.error('Import failed:', e);
      window.alert(String(e?.message ?? e));
    }
  }

  // IR uit de akoestische configuratie van de set als galm gebruiken (0.8.92).
  async function useAcousticsIr(ir) {
    try {
      reverbType = 'convolution';
      reverbIrPath = ir.path;
      reverbIrName = ir.name;
      await applyReverbToBackend();
      persistReverbConfig();
    } catch (e) {
      console.error('IR uit de set niet te laden:', e);
    }
  }

  async function loadReverbIR() {
    try {
      const selected = await open({
        title: tx('settings.reverb_ir_dialog_title'),
        filters: [{ name: tx('dialogs.wav_files'), extensions: ['wav'] }],
        multiple: false,
      });
      if (selected) {
        await invoke('load_impulse_response', { path: selected });
        reverbIrLoaded = true;
        reverbIrName = selected.split(/[/\\]/).pop();
        // Pad per orgel vastleggen zodat de eigen galm een herstart of
        // orgelwissel overleeft (applyReverbToBackend herlaadt hem dan).
        reverbIrPath = selected;
        persistReverbConfig();
      }
    } catch (e) {
      console.error('Failed to load IR:', e);
    }
  }

  // Gedeelde per-orgel-prefs (knopvorm, zwel-/koppel-zichtbaarheid,
  // registervolgorde) en de sfeer van andere vensters volgen. Storage-events zijn tussen
  // WebView2-vensters onbetrouwbaar → 1s-poll met verander-guards zodat een
  // ongewijzigde waarde geen re-render triggert. Draait in ALLE vensters:
  // zo pikt ook het hoofdvenster wijzigingen uit een extra scherm op.
  // De knopmaat hoort hier sinds 0.7.63 niet meer bij: die is per scherm
  // (zie bewaarKnopMaat), anders nam elk scherm binnen een seconde de maat
  // van het andere over — ook die van "Passend" in een klein extra scherm.
  let sharedPrefsInterval = null;
  function refreshSharedPrefs() {
    // Sfeer uit een ander venster (Sfeer & Layout kan in elk venster met de
    // instellingenweergave staan; de andere vensters volgen via deze poll).
    // Vóór de organInfo-guard, want ook zonder orgel moet een extra scherm de
    // nieuwe kleuren krijgen.
    pasSfeerToeAlsGewijzigd();
    if (!organInfo) return;
    const ks = readOrganUiPref('jm-orgue-knob-shape') === 'round' ? 'round' : 'rect';
    if (ks !== knobShape) knobShape = ks;
    try {
      const se = readOrganUiPref('jm-orgue-swell-enabled');
      if (se && se !== JSON.stringify(swellEnabled)) swellEnabled = JSON.parse(se);
    } catch (e) {}
    try {
      const vc = readOrganUiPref('jm-orgue-visible-couplers');
      if (vc && vc !== JSON.stringify(visibleCouplers)) visibleCouplers = JSON.parse(vc);
    } catch (e) {}
    const cp = readOrganUiPref('jm-orgue-coupler-placement') === 'bar' ? 'bar' : 'division';
    if (cp !== couplerPlacement) couplerPlacement = cp;
    const tp = readOrganUiPref('jm-orgue-toy-placement') === 'division' ? 'division' : 'toolbar';
    if (tp !== toyPlacement) toyPlacement = tp;
    try {
      const so = localStorage.getItem(`jm-orgue-stop-order-${organInfo.id || 'default'}`) || '{}';
      if (so !== JSON.stringify(stopOrder)) stopOrder = JSON.parse(so);
    } catch (e) {}
    // Crescendo-matrix/aan-uit uit de backend (bewerkt in een ander venster,
    // piston 41, of de pedaal).
    pollCrescendoConfig();
    // Indeling van de afstandsbediening: wijzigingen uit een EXTRA scherm
    // (koppel-vinkje, knopvorm, registervolgorde) lopen niet door de
    // toggle-functies hierboven; het hoofdvenster publiceert ze alsnog.
    // De verander-guard in publishRemoteLayout voorkomt IPC elke seconde.
    publishRemoteLayout();
  }

  // ===== Afstandsbediening in het netwerk (0.7.38) =====
  // Instellingenblok (Algemene Instellingen): schakelaar, poort, URL('s), QR,
  // nieuw token. Alleen het hoofdvenster laadt/pollt dit (niet in PanelApp).
  let remote = { enabled: false, running: false, port: 8766, token: '', urls: [], qrs: [], qr_svg: null, error: null };
  let remotePortInput = 8766;
  let remoteBusy = false;
  let unlistenRemoteVol = null;
  let unlistenBlower = null;
  let unlistenTrem = null;
  // Uitgangscorrectie gewijzigd in een ander venster of via MIDI (0.7.78):
  // het blok hier opnieuw laden, anders schrijft een latere schuifbeweging
  // een verouderd 'enabled' terug (reviewbevinding).
  let unlistenOutEq = null;
  let eigenVensterLabel = null;
  async function meldOutEqGewijzigd() {
    try {
      const { emit } = await import('@tauri-apps/api/event');
      await emit('jm-orgue:output-eq-changed', { bron: eigenVensterLabel, kind: outEqKind });
    } catch (e) {}
  }
  // De backend frist de kaartnamen één keer per proces op de achtergrond op en
  // meldt dat met 'jm-orgue:library-updated' (get_organ_library wacht daar niet
  // meer op). Promise<UnlistenFn|null>, één keer geregistreerd.
  let libraryUpdatedListener = null;
  async function refreshRemote() {
    try {
      remote = await invoke('get_remote_status');
      remotePortInput = remote.port;
    } catch (e) { console.warn('get_remote_status:', e); }
  }
  async function setRemoteEnabled(on) {
    remoteBusy = true;
    try {
      remote = await invoke('set_remote_enabled', { enabled: on, port: Number(remotePortInput) || 8766 });
    } catch (e) {
      remote = { ...remote, enabled: false, running: false, error: String(e) };
    } finally { remoteBusy = false; }
  }
  async function newRemoteToken() {
    if (!(await confirm(tx('remote.new_token_confirm')))) return;
    try { remote = await invoke('new_remote_token'); }
    catch (e) { remote = { ...remote, error: String(e) }; }
  }

  // ---- Indeling van het externe scherm (0.7.39) ----
  // De afstandsbediening krijgt dezelfde indeling als het registreerscherm:
  // divisievolgorde/-selectie, registervolgorde, alléén de koppels die hier
  // zichtbaar zijn, koppelplaatsing en knopvorm. Plus een keuze welke
  // onderdelen op het externe scherm staan. Alleen het HOOFDVENSTER publiceert
  // (single writer); wijzigingen uit een extra scherm komen via
  // refreshSharedPrefs (localStorage-poll) alsnog hier langs.
  let remoteParts = { couplers: true, tremulant: true, setzer: true, volume: true, panic: true };
  let remoteDivisions = {};        // divisienaam → tonen (afwezig/true = tonen)
  let remoteLayoutReady = false;   // pas publiceren nadat de opgeslagen indeling geladen is
  let lastRemoteLayoutJson = '';   // verander-guard (refreshSharedPrefs draait 1×/s)

  function isRemoteDivisionOn(name) { return remoteDivisions[name] !== false; }

  function toggleRemoteDivision(name, ev) {
    const namen = (displayOrgan?.divisions || []).map(d => d.name);
    // Minstens één divisie moet zichtbaar blijven, anders is het externe
    // scherm leeg (de backend zou een lege lijst als "alles" lezen).
    if (isRemoteDivisionOn(name) && namen.filter(n => isRemoteDivisionOn(n)).length <= 1) {
      if (ev && ev.target) ev.target.checked = true; // vinkje terugzetten
      return;
    }
    remoteDivisions[name] = !isRemoteDivisionOn(name);
    remoteDivisions = remoteDivisions;
    publishRemoteLayout();
  }

  function setRemotePart(key, on) {
    remoteParts = { ...remoteParts, [key]: !!on };
    publishRemoteLayout();
  }

  async function publishRemoteLayout() {
    if (secondary || !remoteLayoutReady || !organInfo) return;
    const divs = displayOrgan?.divisions || [];
    const stop_order = {};
    for (const d of divs) stop_order[d.name] = (d.stops || []).map(s => s.id);
    // De telefoon toont de werken in dezelfde volgorde als de speeltafel. De
    // remote-vinkjes blijven puur een zichtbaarheidsfilter; alleen de volgorde
    // komt van het orgelscherm. Bijvangst: de volgorde wordt hiermee bewaard in
    // .jm-settings.json (commands.rs slaat remote_layout al op) en is van
    // buitenaf te controleren via GET /remote/layout.
    const schermvolgorde = selectedDivisions.length
      ? [...selectedDivisions, ...divs.map(d => d.name).filter(n => !selectedDivisions.includes(n))]
      : divs.map(d => d.name);
    const layout = {
      divisions: schermvolgorde.filter(n => isRemoteDivisionOn(n)),
      visible_couplers: koppelDivisies(displayOrgan?.couplers).flatMap(g => knoppenVan(g.name)).map(c => c.id),
      coupler_placement: couplerPlacement,
      stop_order,
      custom_stop_order: stopOrder,
      knob_shape: knobShape,
      show_couplers: remoteParts.couplers !== false,
      show_tremulant: remoteParts.tremulant !== false,
      show_setzer: remoteParts.setzer !== false,
      show_volume: remoteParts.volume !== false,
      show_panic: remoteParts.panic !== false,
    };
    const json = JSON.stringify(layout);
    if (json === lastRemoteLayoutJson) return;
    lastRemoteLayoutJson = json;
    try {
      await invoke('set_remote_layout', { layout });
      // Bewaren loopt via het bestaande (gedebouncede) autosave-pad in App.svelte.
      dispatch('refreshMidiMappings');
    } catch (e) { console.warn('set_remote_layout:', e); }
  }

  onMount(() => {
    // Layout + knopgrootte worden per orgel geladen in loadUiPrefsForOrgan(); hier alleen
    // een neutrale begin-default vóórdat een orgel geladen is.
    window.addEventListener('click', handleGlobalClick);
    loadSwellBindings();
    swellPollInterval = setInterval(pollDivisionVolumes, 100);
    pollRecorder();
    // Ook de MIDI-opname-status meepollen: een opname kan óók vanaf een extra
    // registerscherm gestart/gestopt worden en moet hier zichtbaar blijven.
    recorderPoll = setInterval(() => { pollRecorder(); pollMidiRec(); }, 500);
    sharedPrefsInterval = setInterval(refreshSharedPrefs, 1000);
    // Hoofdvolume gewijzigd, waar dan ook (een ander venster, de
    // afstandsbediening, de test-API): de schuiven in DIT venster volgen,
    // zonder echo naar de backend (die heeft de waarde al). Een wijziging
    // uit dit venster zelf negeren: die staat hier al, en tijdens het slepen
    // zou een late echo de duim terugzetten.
    (async () => {
      try {
        const { getCurrentWindow } = await import('@tauri-apps/api/window');
        const eigenLabel = getCurrentWindow().label;
        unlistenRemoteVol = await listen('jm-orgue:master-volume', (e) => {
          const p = e.payload || {};
          if (p.bron === eigenLabel) return;
          if (typeof p.db === 'number' && p.db !== volume) volume = p.db;
        });
        eigenVensterLabel = eigenLabel;
        unlistenKlank = await listen('jm-orgue:klank-gewijzigd', (e) => neemKlankOver(e.payload));
        unlistenOutEq = await listen('jm-orgue:output-eq-changed', (e) => {
          const p = e.payload || {};
          if (p.bron === eigenLabel) return;
          if (outEqSaveTimer) return; // eigen wijziging nog onderweg
          laadOutEq();
        });
        // Motor-stand gewijzigd op een ander scherm (0.9.11): DIT venster
        // volgt zonder zelf opnieuw de backend te schakelen.
        unlistenBlower = await listen('jm-orgue:blower-changed', (e) => {
          const p = e.payload || {};
          if (typeof p.active === 'boolean' && p.active !== motorAan) motorAan = p.active;
        });
        // Tremulant-stand gewijzigd op een ander scherm (0.9.11): zelfde
        // route — alleen de lokale knop-stand bijwerken, niet opnieuw naar
        // de backend sturen (die weet het al en zou een echo-loop maken).
        unlistenTrem = await listen('jm-orgue:tremulant-changed', (e) => {
          const p = e.payload || {};
          if (p.division && typeof p.active === 'boolean' && tremActive[p.division] !== p.active) {
            tremActive[p.division] = p.active;
            tremActive = tremActive;
          }
        });
      } catch (e) {}
    })();
    if (!secondary) {
      refreshRemote();
    }
  });

  onDestroy(() => {
    window.removeEventListener('click', handleGlobalClick);
    if (unlistenOutEq) { unlistenOutEq(); unlistenOutEq = null; }
    if (swellPollInterval) clearInterval(swellPollInterval);
    if (recorderPoll) clearInterval(recorderPoll);
    if (midiRecPoll) clearInterval(midiRecPoll);
    if (midiSpelerPoll) { clearInterval(midiSpelerPoll); midiSpelerPoll = null; }
    if (archivePoll) clearInterval(archivePoll);
    if (crescLivePoll) clearInterval(crescLivePoll);
    if (sharedPrefsInterval) clearInterval(sharedPrefsInterval);
    if (unlistenRemoteVol) unlistenRemoteVol();
    if (unlistenKlank) unlistenKlank();
    clearTimeout(klankTimer);
    if (fbLearningId || kbLearnModal?.step === 1 || kbLearnModal?.step === 2) stopToetsWachten();
    if (unlistenBlower) { unlistenBlower(); unlistenBlower = null; }
    if (unlistenTrem) { unlistenTrem(); unlistenTrem = null; }
    if (libraryUpdatedListener) libraryUpdatedListener.then(un => { if (un) un(); });
  });

  // Live crescendo-pedaalstand volgen: werkt de balk bij terwijl de gebruiker het
  // pedaal beweegt (of min/max instelt), zodat je direct ziet wat er gebeurt.
  // Alleen pollen wanneer de bewerkbalk ook zichtbaar is (orgel-instellingen) —
  // scheelt 10 IPC-calls/s per venster in de andere weergaven.
  let crescLivePoll = null;
  $: {
    if (activeView === 'orgel-instellingen' && !crescLivePoll) {
      crescLivePoll = setInterval(pollCrescLive, 100);
    } else if (activeView !== 'orgel-instellingen' && crescLivePoll) {
      clearInterval(crescLivePoll);
      crescLivePoll = null;
    }
  }
  async function pollCrescLive() {
    try {
      const r = await invoke('get_crescendo_state'); // [enabled, stage, total]
      if (Array.isArray(r) && r.length === 3) {
        crescLiveEnabled = r[0];
        crescLiveStage = r[1];
        crescLiveTotal = r[2];
        // Houd de bewerk-balk in sync met de werkelijke (pedaal-gestuurde) stand
        // én de aan/uit-stand (piston/paneel) — zonder terug te schrijven.
        crescendoStage = r[1];
        if (r[0] !== crescendoEnabled && Date.now() >= crescDirtyUntil) crescendoEnabled = r[0];
      }
    } catch (e) {}
  }
  let crescLiveEnabled = false;
  let crescLiveStage = 0;
  let crescLiveTotal = 0;

  function toggleMainLayout() {
    mainLayout = mainLayout === 'horizontal' ? 'vertical' : 'horizontal';
    if (secondary) {
      // Per scherm onthouden — niet in de gedeelde main-layout-key, anders
      // vechten hoofdvenster en panelen om dezelfde waarde.
      savePanelState(organInfo?.id, panelNumber, { layout: mainLayout });
    } else {
      localStorage.setItem(organUiKey('jm-orgue-main-layout'), mainLayout);
    }
  }

  // Registerknop-grootte aanpassen (min-breedte in px); per scherm en per
  // orgel persistent (bewaarKnopMaat).
  function adjustStopSize(delta) {
    stopSize = Math.max(70, Math.min(220, stopSize + delta));
    bewaarKnopMaat();
  }

  // Registerknop-hoogte aanpassen; per scherm en per orgel, net als de breedte.
  function adjustStopHeight(delta) {
    stopHeight = Math.max(STOP_HEIGHT_MIN, Math.min(STOP_HEIGHT_MAX, stopHeight + delta));
    bewaarKnopMaat();
  }

  // Hoofdbalk + statusbalk van het hoofdvenster aan/uit. Levert ~90px hoogte —
  // op een klein scherm het verschil tussen wel en niet passen. Extra schermen
  // hebben dit al langer (PanelApp, showHeader).
  function toggleMainChrome() {
    showMainChrome = !showMainChrome;
    localStorage.setItem(organUiKey('jm-orgue-main-chrome'), showMainChrome ? '1' : '0');
    dispatch('setMainChrome', showMainChrome);
  }

  // ===== Passend maken =====
  let divisionsEl = null;
  let fitMelding = '';
  let fitMeldingTimer = null;

  // Aantal knoppen in één divisie: registers + tremulant + koppels die bij het
  // klavier staan. Exact wat .stops-grid rendert.
  function knopAantalVoor(d) {
    if (!d) return 1;
    let n = d.stops.length;
    if (d.stops.some(s => s.has_tremulant) || tremLfoEnabled[d.name]) n += 1;
    if (couplerPlacement === 'division') {
      n += (displayOrgan?.couplers || []).filter(
        c => c.display_in_division === d.name && isCouplerVisible(c.id)).length;
    }
    return Math.max(1, n);
  }

  // ===== Breedte van een werk in de kolommenweergave =====
  // Een werk is precies zo breed als het aan kolommen nodig heeft, en een
  // kolom is precies één knop breed. Liet je de werken de rij opvullen, dan
  // rekte de kolom van een smal werk mee en werden díe knoppen breder dan de
  // rest — dat oogt willekeurig. Wat overblijft gaat nu als gelijke ruimte
  // tussen de werken (justify-content: space-evenly in styles.css).
  const GRID_GAP = 6.4;      // .stops-grid column-gap 0.4rem
  const GRID_PAD = 16;       // .stops-grid padding 0.5rem links + rechts
  const DIV_RAND = 4;        // .division border 2px links + rechts
  // Vaste hoogte boven de kolommenband, alleen als eerste schatting tot de
  // band zelf gemeten is: containerpadding 24 + rand 4 + divisiekop ~29 +
  // gridpadding 16.
  const BAND_SCHATTING = 73;

  let divisionsH = 0;        // hoogte van de container (bind:clientHeight)
  let bandHoogte = 0;        // gemeten hoogte van een kolommenband

  // De bandhoogte hangt aan de containerhoogte en de divisiekop, niet aan het
  // aantal kolommen — meten leidt dus niet tot een kringetje.
  async function meetBand() {
    await tick();
    const g = divisionsEl?.querySelector('.stops-grid');
    if (g && g.clientHeight && g.clientHeight !== bandHoogte) bandHoogte = g.clientHeight;
  }
  $: bandPeiling = `${divisionsH}|${stopHeight}|${stopSize}|${mainLayout}|${selectedDivisions.length}`;
  $: if (divisionsEl && bandPeiling) meetBand();

  // Ronde knoppen staan verder uit elkaar (.stops-grid.knobs-round: column-gap
  // 0.85rem) en zijn even hoog als breed. Rekende de breedte hier met de gap
  // en hoogte van de rechthoekige knop, dan paste er één kolom minder in dan
  // berekend en rekte de overgebleven kolom op tot een reuzencirkel.
  const GRID_GAP_ROND = 13.6;
  $: kolomGap = knobShape === 'round' ? GRID_GAP_ROND : GRID_GAP;

  // Breedte van het venster, voor de effectieve knopmaat (--stop-w in
  // styles.css): de gekozen maat, maar evenredig kleiner onder 1400px.
  let vensterBreedte = typeof window !== 'undefined' ? window.innerWidth : 1400;
  $: knopBreedte = Math.min(stopSize, stopSize * vensterBreedte / 1400);
  $: knopHoogteEcht = knobShape === 'round' ? knopBreedte : stopHeight;

  // Hoeveel knoppen passen er onder elkaar in één kolom?
  $: bandRijen = (() => {
    const h = bandHoogte || Math.max(0, divisionsH - BAND_SCHATTING);
    return Math.max(1, Math.floor((h + GRID_GAP) / (knopHoogteEcht + GRID_GAP)));
  })();

  // Als tabel, niet als functie-aanroep in de markup: Svelte volgt een
  // functie-aanroep daar niet, en dan verspringt de breedte niet mee.
  $: divisieStijlen = (() => {
    const m = {};
    // Deze drie worden binnen knopAantalVoor gelezen; hier noemen zodat Svelte
    // ze als afhankelijkheid ziet.
    void couplerPlacement; void visibleCouplers; void tremLfoEnabled;
    if (!displayOrgan) return m;
    for (const naam of selectedDivisions) {
      const d = displayOrgan.divisions.find(x => x.name === naam);
      if (!d) continue;
      const k = Math.max(1, Math.ceil(knopAantalVoor(d) / bandRijen));
      // +1px speling: zit de breedte precies op de grens, dan kan een
      // afrondingsverschil de browser één kolom minder laten kiezen.
      const vast = (k - 1) * kolomGap + GRID_PAD + DIV_RAND + 1;
      m[naam] = `flex: 0 0 auto; width: calc(${k} * var(--stop-w, 100px) + ${vast}px)`;
    }
    return m;
  })();

  function toonFitMelding(tekst) {
    fitMelding = tekst;
    clearTimeout(fitMeldingTimer);
    fitMeldingTimer = setTimeout(() => { fitMelding = ''; }, 4000);
  }

  // Past alles echt in beeld? We METEN het in plaats van het te voorspellen:
  // de CSS is de waarheid, en een rekenmodel ernaast loopt er vroeg of laat
  // naast (de kolombreedte van een multi-column band bijvoorbeeld hangt af van
  // de langste registernaam). Een scrollbalk, waar dan ook, betekent niet past.
  function pastEcht() {
    if (!divisionsEl) return true;
    const marge = 1; // alleen afrondingsruis bij niet-hele pixels toestaan
    if (divisionsEl.scrollWidth > divisionsEl.clientWidth + marge) return false;
    if (divisionsEl.scrollHeight > divisionsEl.clientHeight + marge) return false;
    for (const g of divisionsEl.querySelectorAll('.stops-grid')) {
      if (g.scrollWidth > g.clientWidth + marge) return false;
      if (g.scrollHeight > g.clientHeight + marge) return false;
      // Staat een band al opzij geschoven, dan valt er per definitie iets
      // buiten beeld — en dan kloppen de metingen hieronder ook niet meer.
      if (g.scrollLeft > 0 || g.scrollTop > 0) return false;
      // Een kolommenband kan overlopen zonder dat scrollWidth meegroeit; kijk
      // daarom ook of er knoppen buiten hun eigen band vallen.
      const gr = g.getBoundingClientRect();
      for (const k of g.querySelectorAll('.stop-knob')) {
        const r = k.getBoundingClientRect();
        if (r.right > gr.right + marge || r.bottom > gr.bottom + marge
          || r.left < gr.left - marge || r.top < gr.top - marge) return false;
      }
    }
    return true;
  }

  // Hoeveel registerknoppen staan er buiten beeld? Alleen voor de melding als
  // zelfs de kleinste stand niet genoeg is.
  function knoppenBuitenBeeld() {
    if (!divisionsEl) return 0;
    const c = divisionsEl.getBoundingClientRect();
    let n = 0;
    for (const g of divisionsEl.querySelectorAll('.stops-grid')) {
      // Tellen tegen de band waarin de knop zit én tegen de container: een
      // knop die uit zijn eigen kolommenband is geschoven is net zo goed
      // onzichtbaar als een knop die buiten het scherm valt.
      const gr = g.getBoundingClientRect();
      for (const k of g.querySelectorAll('.stop-knob')) {
        const r = k.getBoundingClientRect();
        const buitenBand = r.right > gr.right + 2 || r.bottom > gr.bottom + 2;
        const buitenScherm = r.right > c.right + 2 || r.bottom > c.bottom + 2
          || r.left < c.left - 2 || r.top < c.top - 2;
        if (buitenBand || buitenScherm) n++;
      }
    }
    return n;
  }

  // Ladder van knopmaten, van rustig naar compact. Groter dan de gewone maat
  // (100 breed, 56 hoog) hoeft niet: we zoeken de rustigste stand die past.
  const FIT_LADDER = (() => {
    const l = [];
    for (const w of [100, 85, 70]) for (const h of [56, 49, 42, 35, 28]) l.push({ w, h });
    return l.sort((a, b) => (b.w * b.h) - (a.w * a.h));
  })();

  let fitBezig = false;
  async function passendMaken() {
    if (!divisionsEl || !displayOrgan || fitBezig) return;
    fitBezig = true;
    try {
      // Staat hij al goed? Dan niets veranderen — ook niet als de gebruiker
      // zelf een grotere maat heeft gekozen.
      await tick();
      if (pastEcht()) { toonFitMelding($t('toolbar.fit_done')); return; }
      // Huidige indeling eerst: niet omschakelen als het zo ook kan.
      const indelingen = mainLayout === 'vertical' ? ['vertical', 'horizontal'] : ['horizontal', 'vertical'];
      // Past niets, dan willen we niet in de laatst geprobeerde stand blijven
      // hangen (dat is toevallig de slechtste), maar in de stand waarin de
      // minste registers buiten beeld vallen.
      let minst = null;
      for (const layout of indelingen) {
        if (layout !== mainLayout) toggleMainLayout();
        for (const { w, h } of FIT_LADDER) {
          stopSize = w;
          stopHeight = h;
          await tick();
          if (pastEcht()) {
            bewaarKnopMaat();
            toonFitMelding($t('toolbar.fit_done'));
            return;
          }
          const buiten = knoppenBuitenBeeld();
          if (!minst || buiten < minst.buiten) minst = { layout, w, h, buiten };
        }
      }
      if (minst) {
        if (minst.layout !== mainLayout) toggleMainLayout();
        stopSize = minst.w;
        stopHeight = minst.h;
        await tick();
      }
      bewaarKnopMaat();
      const buitenBeeld = knoppenBuitenBeeld();
      toonFitMelding(buitenBeeld > 0
        ? $t('toolbar.fit_short').replace('{n}', buitenBeeld)
        : $t('toolbar.fit_done'));
    } finally {
      fitBezig = false;
    }
  }

  // De knophoogte gaat als gewone inline-stijl mee, niet alleen als CSS-
  // variabele: WebView2 loste `min-height: var(--stop-h)` niet opnieuw op als
  // alleen die variabele veranderde, waardoor de knop op 56px bleef staan.
  // Bij ronde knoppen niet: die ontlenen hun hoogte aan de breedte (1:1).
  $: knopHoogteStijl = knobShape === 'round' ? '' : `height:${stopHeight}px;min-height:${stopHeight}px;`;

  // Knopmaat bewaren voor DIT scherm. Het hoofdvenster schrijft zijn
  // per-orgel-sleutels, een extra scherm zijn eigen panel-state: elke sleutel
  // heeft één schrijver, en + / − / Passend in het ene scherm laat de andere
  // schermen ongemoeid.
  function bewaarKnopMaat() {
    if (secondary) {
      savePanelState(organInfo?.id, panelNumber, { stopSize, stopHeight });
    } else {
      localStorage.setItem(organUiKey('jm-orgue-stop-size'), String(stopSize));
      localStorage.setItem(organUiKey('jm-orgue-stop-height'), String(stopHeight));
    }
  }

  // Vorm van de registerknoppen (rechthoekig ↔ rond); per orgel persistent en
  // gedeeld door alle schermen: de andere vensters volgen via refreshSharedPrefs.
  function toggleKnobShape() {
    knobShape = knobShape === 'round' ? 'rect' : 'round';
    localStorage.setItem(organUiKey('jm-orgue-knob-shape'), knobShape);
    publishRemoteLayout();
  }

  // ---- Extra register-vensters: per orgel onthouden en herstellen ----
  // Het hoofdvenster is de enige schrijver van de lijst "open schermen"
  // (jm-orgue-panels-open-<orgelhash>); elk scherm bewaart zelf zijn
  // divisiekeuze + positie/grootte onder jm-orgue-panel-state-<nr>-<orgelhash>
  // (zie PanelApp). Zo heeft elke sleutel één schrijver en zijn er geen races.
  function panelsOpenKey() { return organUiKey('jm-orgue-panels-open'); }
  function savePanelsOpenList() {
    try {
      localStorage.setItem(panelsOpenKey(), JSON.stringify(openPanels.map(p => p.number).sort((a, b) => a - b)));
    } catch (e) {}
  }

  // Vensters die de app zélf sluit (orgelwissel/afsluiten) mogen de bewaarde
  // lijst NIET wijzigen — anders "vergeet" de app welke schermen je open had.
  // Telt hoeveel destroyed-events programmatisch (te verwachten) zijn.
  let panelCloseGuard = 0;

  // Open extra register window. Geëxporteerd zodat App.svelte het kan aanroepen
  // ("Nieuw scherm" vanuit een extra venster komt als Tauri-event bij App binnen).
  export async function openPanel() { return openExtraWindow(); }

  // Alle extra vensters sluiten ZONDER de bewaarde per-orgel-lijst te wijzigen.
  // Aangeroepen (via App.closeExtraPanels) bij orgelwissel en bij afsluiten.
  export async function closeAllPanels() {
    if (secondary) return; // vensterbeheer is exclusief het hoofdvenster
    try {
      // Panelen laten weten dat dít programmatisch sluiten is (orgelwissel/
      // afsluiten) — anders zou hun kruisje-handler de hele app afsluiten (0.7.21).
      try {
        const { emit } = await import('@tauri-apps/api/event');
        await emit('jm-orgue:panels-closing');
      } catch (e) {}
      const { getAllWebviewWindows } = await import('@tauri-apps/api/webviewWindow');
      const wins = (await getAllWebviewWindows()).filter(w => w.label && w.label.startsWith('panel-'));
      panelCloseGuard += wins.length;
      // Direct leegmaken: restorePanels() kan dan meteen verse vensters openen
      // zonder dat de nummers van de (nog sluitende) oude vensters bezet lijken.
      openPanels = [];
      for (const w of wins) {
        try { await w.close(); } catch (e) { panelCloseGuard = Math.max(0, panelCloseGuard - 1); }
      }
    } catch (e) { /* niet in Tauri of geen extra vensters */ }
  }

  // Heropen de schermen die bij dít orgel open stonden (na het laden van het orgel).
  export async function restorePanels() {
    if (secondary) return; // vensterbeheer is exclusief het hoofdvenster
    if (!organInfo) return;
    let numbers = [];
    try { numbers = JSON.parse(localStorage.getItem(panelsOpenKey()) || '[]'); } catch (e) {}
    if (!Array.isArray(numbers)) numbers = [];
    // Migratie: oudere versies bewaarden alleen het AANTAL vensters in de sessie.
    if (numbers.length === 0) {
      try {
        const sess = JSON.parse(localStorage.getItem('jm-orgue-session') || '{}');
        if (Array.isArray(sess.openPanels) && sess.openPanels.length > 0) {
          numbers = sess.openPanels.map((_, i) => i + 2);
          delete sess.openPanels;
          localStorage.setItem('jm-orgue-session', JSON.stringify(sess));
        }
      } catch (e) {}
    }
    for (const n of numbers) {
      if (Number.isInteger(n) && n >= 2 && !openPanels.some(p => p.number === n)) {
        await openExtraWindow(n);
      }
    }
  }

  async function openExtraWindow(restoreNumber = null) {
    if (secondary) {
      // "Nieuw scherm" vanuit een extra venster: het hoofdvenster beheert de
      // vensterlijst (enige schrijver van jm-orgue-panels-open) — doorsturen.
      try {
        const { emit } = await import('@tauri-apps/api/event');
        await emit('jm-orgue:open-panel');
      } catch (e) { console.error('Nieuw scherm aanvragen mislukt:', e); }
      return;
    }
    try {
      const { WebviewWindow } = await import('@tauri-apps/api/webviewWindow');
      // Nummer: bij herstel het bewaarde nummer, anders het laagste vrije.
      // (restoreNumber kan ook een MouseEvent zijn als de knop direct doorgeeft.)
      let screenNum;
      if (Number.isInteger(restoreNumber) && restoreNumber >= 2) {
        screenNum = restoreNumber;
      } else {
        const usedNumbers = openPanels.map(p => p.number);
        screenNum = 2;
        while (usedNumbers.includes(screenNum)) screenNum++;
      }
      // Bewaarde positie/grootte van dít scherm bij dít orgel (door het scherm
      // zelf weggeschreven — zie PanelApp.saveGeometry).
      let st = null;
      try { st = JSON.parse(localStorage.getItem(organUiKey(`jm-orgue-panel-state-${screenNum}`)) || 'null'); } catch (e) {}
      // Schermnummer in het label: twee opens binnen dezelfde milliseconde
      // (sessie-herstel!) kregen anders hetzélfde label → venster 2 faalde
      // stil en werd door de error-handler ook nog uit de bewaarde lijst gewist.
      const label = `panel-${screenNum}-${Date.now()}`;
      const offset = openPanels.length;
      // Fysieke geometrie (px/py/pw/ph, 0.7.21) wordt NA aanmaak toegepast via
      // setPosition/setSize — de config-x/y zijn logisch en misplaatsten
      // vensters op een tweede beeldscherm met andere schaal. Oude logische
      // opslag (x/y/width/height) dient alleen nog als beginschatting.
      const hasPhysical = st && typeof st.px === 'number';
      const webview = new WebviewWindow(label, {
        url: `index.html#panel&n=${screenNum}`,
        title: tx('dialogs.panel_window_title').replace('{n}', String(screenNum)),
        width: (!hasPhysical && st && st.width >= 200) ? Math.min(st.width, 4000) : 700,
        height: (!hasPhysical && st && st.height >= 150) ? Math.min(st.height, 4000) : 500,
        decorations: true,
        resizable: true,
        center: false,
        x: (!hasPhysical && st && typeof st.x === 'number') ? st.x : 100 + (offset * 30),
        y: (!hasPhysical && st && typeof st.y === 'number') ? st.y : 100 + (offset * 30),
      });
      if (hasPhysical || (st && (st.maximized || st.fullscreen))) {
        // Eerst de gewone stand (dan staat het venster op het juiste scherm),
        // daarna pas volledig scherm als dit scherm dat zo had. Het paneel
        // leest zijn werkelijke stand zelf af met isFullscreen(); het
        // hoofdvenster schrijft de panel-state niet (één schrijver).
        webview.once('tauri://created', async () => {
          try {
            await pasVensterstandToe(webview, st, {
              minW: 200, minH: 150, volledigScherm: st.fullscreen === true,
            });
          } catch (e) { /* venster blijft dan op de beginschatting staan */ }
        });
      }
      const panelEntry = { label, number: screenNum };
      openPanels = [...openPanels, panelEntry];
      savePanelsOpenList();
      webview.once('tauri://destroyed', () => {
        openPanels = openPanels.filter(p => p.label !== label);
        if (panelCloseGuard > 0) panelCloseGuard--; // programmatisch gesloten → lijst bewaren
        else savePanelsOpenList();                  // gebruiker sloot het venster zelf
      });
      webview.once('tauri://error', (e) => {
        console.error('Window creation error:', e);
        openPanels = openPanels.filter(p => p.label !== label);
        savePanelsOpenList();
      });
    } catch (e) {
      console.error('Failed to open window:', e);
      alert(tx('register_panel.window_open_failed') + ': ' + e);
    }
  }

  async function openOrganFile() {
    try {
      const selected = await open({
        multiple: false,
        filters: [{
          name: tx('dialogs.organ_definition_filter'),
          // Hauptwerk-sets gebruiken *.Organ_Hauptwerk_xml; de backend routeert
          // beide via do_load_organ (is_organ_file_id).
          extensions: ['organ', 'orgue', 'rar', 'Organ_Hauptwerk_xml', 'CustomOrgan_Hauptwerk_xml']
        }]
      });
      if (selected) {
        dispatch('loadOrgan', selected);
      }
    } catch (e) {
      console.error('Failed to open file dialog:', e);
    }
  }

  async function scanSampleFolder() {
    try {
      const selected = await open({
        multiple: false,
        directory: true,
        title: tx('dialogs.sample_folder_title')
      });
      if (selected) {
        dispatch('scanFolder', selected);
      }
    } catch (e) {
      console.error('Failed to open folder dialog:', e);
    }
  }

  // ---- Online samplesets (bibliotheek-downloads) ----
  // Manifest in onze eigen repo; raw.githubusercontent.com staat CORS toe
  // (zelfde patroon als de update-check). Faalt stil: geen internet = geen
  // downloadkaarten, de bibliotheek werkt gewoon door.
  const SAMPLESETS_MANIFEST = 'https://raw.githubusercontent.com/orgelmaker/JM-Orgue/master/samplesets.json';
  // Vaste verwijzingen naar makers die vrij te gebruiken samplesets aanbieden.
  // JM-Orgue leest hun Hauptwerk- en GrandOrgue-bestanden rechtstreeks in.
  const SAMPLESET_BRONNEN = [
    { naam: 'Piotr Grabowski', url: 'https://piotrgrabowski.pl/instruments/', toon: 'piotrgrabowski.pl' },
    { naam: 'Sonus Paradisi', url: 'https://www.sonusparadisi.cz/en/blog/category/free-stuff/', toon: 'sonusparadisi.cz' },
    { naam: 'Lars Palo', url: 'https://familjenpalo.se/vpo/download/', toon: 'familjenpalo.se' },
    { naam: "Augustine's Virtual Organs", url: 'https://hauptwerk-augustine.info/Completely_free_samples.php', toon: 'hauptwerk-augustine.info' },
  ];
  // Handleiding (0.8.96): de PDF in de taal van het programma, rechtstreeks
  // uit de repository; onbekende taal → Engels.
  const HANDLEIDING_TALEN = ['nl', 'en', 'fr', 'de', 'pl', 'it', 'es'];
  function handleidingUrl(taal) {
    const l = HANDLEIDING_TALEN.includes(taal) ? taal : 'en';
    return `https://github.com/orgelmaker/JM-Orgue/raw/master/VirtualPipeOrgan/docs/handleiding/JM-Orgue-handleiding.${l}.pdf`;
  }

  async function openExterneLink(url) {
    try { await invoke('open_external_url', { url }); } catch (e) { console.error(e); }
  }
  // Het hele manifest (ook de sets die al geïnstalleerd zijn: hun waarschuwing blijft zichtbaar).
  let alleOnlineSets = [];
  // Is het manifest binnengehaald? Zonder internet geen downloadtegels.
  let manifestGelukt = false;
  // Sets die de app zelf heeft gedownload: manifest-id → map. Bewaard, zodat de tegel ook
  // bij een afwijkende orgelnaam of mapnaam verdwijnt zodra het orgel in de bibliotheek staat.
  let gedownload = {};
  try { gedownload = JSON.parse(localStorage.getItem('jm-orgue-gedownloade-sets') || '{}') || {}; } catch (e) { gedownload = {}; }
  // Met welke manifest-versie elke zelf gedownloade set binnenkwam: manifest-id → versie (getal).
  // Nodig om een geïnstalleerde set als "bij te werken" te tonen zodra het manifest een hoger
  // versienummer draagt (0.9.59). Sets die vóór deze functie binnenkwamen hebben nog geen versie;
  // die krijgen versie 1 (het manifest begon op 1), zodat ook zij een update zien.
  let gedownloadeVersies = {};
  try { gedownloadeVersies = JSON.parse(localStorage.getItem('jm-orgue-gedownloade-set-versies') || '{}') || {}; } catch (e) { gedownloadeVersies = {}; }
  {
    let gewijzigd = false;
    for (const id of Object.keys(gedownload)) {
      if (!Number.isFinite(Number(gedownloadeVersies[id]))) { gedownloadeVersies[id] = 1; gewijzigd = true; }
    }
    if (gewijzigd) { try { localStorage.setItem('jm-orgue-gedownloade-set-versies', JSON.stringify(gedownloadeVersies)); } catch (e) { /* geen opslag */ } }
  }
  // Wat nog te downloaden valt, AFGELEID van manifest, bibliotheek en gedownloade sets: zo
  // klopt de lijst op elk moment. Tot 0.9.50 werd hij op één moment uitgerekend (direct na de
  // download, vóór het orgel in de bibliotheek stond) en bleef een net geïnstalleerde set
  // aangeboden. De vergelijking (lib/aanbod.js) is ongevoelig voor schrijfwijze van letters.
  let onlineSets = [];
  $: onlineSets = manifestGelukt ? nogTeDownloaden(alleOnlineSets, libraryOrgans, gedownload) : [];
  // Geïnstalleerde sets waarvan het manifest een nieuwere versie heeft: als "update" in het aanbod.
  let updateSets = [];
  $: updateSets = manifestGelukt ? teUpdaten(alleOnlineSets, libraryOrgans, gedownload, gedownloadeVersies) : [];

  // Diagnose (0.9.56): blijft een set aangeboden terwijl je hem denkt te hebben, dan staat in het logboek waarom het
  // filter hem niet herkent. Pas loggen als de bibliotheek echt geladen is (anders staat er bij het opstarten even
  // een misleidende regel), en één keer per situatie (set, aantal orgels, plek van de download).
  let bibliotheekGeladen = false;
  const aanbodGelogd = new Set();
  function logAanbodNietHerkend(sets, organen, gedl) {
    for (const s of sets) {
      const sleutel = `${s.id}|${organen.length}|${gedl?.[s.id] || ''}`;
      if (aanbodGelogd.has(sleutel)) continue;
      aanbodGelogd.add(sleutel);
      invoke('log_scherm', { tekst: 'Aanbod: ' + waaromNiet(s, organen, gedl) }).catch(() => {});
    }
  }
  $: if (manifestGelukt && bibliotheekGeladen) logAanbodNietHerkend(onlineSets, libraryOrgans, gedownload);

  // Tekst uit het samplesets-manifest (samplesets.json op GitHub) in de
  // gekozen taal. De Nederlandse tekst staat in het veld zelf — oudere
  // app-versies lezen alleen dat — en vertalingen onder `vertalingen.<taal>`.
  // Terugval: Engels, dan Nederlands, net als lib/i18n.js.
  // `taal` gaat als argument mee zodat Svelte de markup opnieuw rendert bij
  // een taalwissel (een functie-aanroep zelf volgt hij niet).
  function manifestTekst(s, veld, taal) {
    if (!s) return '';
    if (taal && taal !== 'nl') {
      const v = s.vertalingen?.[taal]?.[veld] || s.vertalingen?.en?.[veld];
      if (v) return v;
    }
    return s[veld] || '';
  }

  // Waarschuwing bij een geïnstalleerde set, gezocht op naam of mapnaam.
  $: letOpPerSet = Object.fromEntries(
    (alleOnlineSets || [])
      .filter(s => s.let_op)
      .flatMap(s => {
        const tekst = manifestTekst(s, 'let_op', $locale);
        return [
          [String(s.naam || '').toLowerCase(), tekst],
          [String(s.map_naam || s.naam || '').toLowerCase(), tekst],
        ];
      })
  );
  // LET OP: een functie-aanroep in de markup wordt door Svelte niet gevolgd —
  // het manifest komt ná de eerste render binnen, dus dan zou de waarschuwing
  // nooit verschijnen. Daarom een afgeleide tabel die wél in de markup staat.
  $: letOpPerOrgel = Object.fromEntries(
    (libraryOrgans || []).map((o) => {
      const map = setFolderKey(o);
      const tekst = letOpPerSet[String(o?.name || '').toLowerCase()]
                 || (map ? letOpPerSet[map] : null)
                 || null;
      return [organSleutel(o), tekst];
    }).filter(([, tekst]) => tekst)
  );
  function organSleutel(o) {
    return String(o?.source_path || o?.name || '');
  }
  let onlineBusy = null;   // id van de lopende download
  let onlinePct = 0;
  let onlineFase = 'download';
  // Mapnaam van een bibliotheek-entry: bij een .organ de map waarin het
  // bestand staat, bij een sample-map de map zelf. De naam van een set kan
  // veranderen (JM-Rec-sets heten nu "Kerk - Bouwer - Plaats"), de mapnaam
  // niet — daarom bepaalt die of een online set al geïnstalleerd is.
  function setFolderKey(o) {
    const delen = String(o?.source_path || '').replace(/\\/g, '/').split('/').filter(Boolean);
    if (o?.source_type === 'organ_file') delen.pop();
    return (delen.pop() || '').toLowerCase();
  }

  // De opstart-splash in App.svelte wacht op deze eerste ronde (zie
  // onlineSetsSettled daar), zodat het blok "Online beschikbaar" er meteen
  // staat in plaats van ná het startscherm in te ploffen. Eén melding per
  // venster: latere verversingen (na een download of verwijderen) tellen niet.
  let onlineSetsGemeld = false;
  function meldOnlineSetsKlaar() {
    if (onlineSetsGemeld || secondary) return;
    onlineSetsGemeld = true;
    dispatch('onlineSetsSettled');
  }

  async function refreshOnlineSets() {
    try {
      const res = await fetch(SAMPLESETS_MANIFEST, { cache: 'no-cache' });
      if (!res.ok) { manifestGelukt = false; return; }
      const mf = await res.json();
      alleOnlineSets = mf.samplesets || [];
      manifestGelukt = true;
    } catch (e) { manifestGelukt = false; }
    finally {
      // Eerst laten uitrekenen wat te tonen is, dan pas de opstart-splash vrijgeven.
      await tick();
      meldOnlineSetsKlaar();
    }
  }
  async function downloadOnlineSet(s) {
    if (onlineBusy) return;
    let un = null;
    try {
      const basis = await open({ multiple: false, directory: true, title: tx('library.download_where') });
      if (!basis) return;
      onlineBusy = s.id; onlinePct = 0; onlineFase = 'download';
      const { listen } = await import('@tauri-apps/api/event');
      un = await listen('jm-orgue:sampleset-download', (e) => {
        if (e.payload?.id === s.id) { onlinePct = e.payload.pct || 0; onlineFase = e.payload.fase || 'download'; }
      });
      const pad = await invoke('download_sampleset', {
        id: s.id, url: s.zip_url, doelMap: `${basis}/${s.map_naam || s.naam}`,
      });
      // Onthouden waar deze set staat: zodra het orgel in de bibliotheek staat is hij
      // geïnstalleerd, hoe het orgel of de map ook heet.
      gedownload = { ...gedownload, [s.id]: pad };
      try { localStorage.setItem('jm-orgue-gedownloade-sets', JSON.stringify(gedownload)); } catch (e) { /* geen opslag: de naamvergelijking blijft */ }
      // Onthoud met welke manifest-versie de set binnenkwam, zodat een latere hogere versie als update verschijnt.
      gedownloadeVersies = { ...gedownloadeVersies, [s.id]: Number(s.versie) || 1 };
      try { localStorage.setItem('jm-orgue-gedownloade-set-versies', JSON.stringify(gedownloadeVersies)); } catch (e) { /* geen opslag */ }
      // Zelfde route als "Scan map": laadt het orgel en zet het in de bibliotheek.
      dispatch('scanFolder', pad);
    } catch (e) {
      // Door de gebruiker afgebroken: geen foutmelding, het is geen fout.
      if (!String(e).includes('[geannuleerd]')) {
        alert(`${tx('library.download_failed')}: ${e}`);
      }
    } finally {
      if (un) un();
      onlineBusy = null;
    }
  }
  function annuleerDownload(s) {
    invoke('cancel_sampleset_download', { id: s.id }).catch(() => {});
  }

  // Een geïnstalleerde set bijwerken naar de nieuwste versie: op dezelfde plek vervangen.
  // De nieuwe versie wordt eerst naast de oude uitgepakt (tijdelijke map) en pas daarna
  // omgewisseld, zodat een mislukte download de oude set niet beschadigt. De set die nú
  // geladen is wordt niet bijgewerkt — zijn bestanden zijn in gebruik.
  async function werkSetBij(s) {
    if (onlineBusy) return;
    const oudPad = gedownload?.[s.id];
    if (!oudPad) { return downloadOnlineSet(s); }   // vangnet: plek onbekend → gewone download
    const geladen = normPad(organInfo?.location || organInfo?.id || '');
    const doelN = normPad(oudPad);
    if (geladen && (geladen === doelN || geladen.startsWith(doelN + '/'))) {
      alert(tx('library.update_loaded'));
      return;
    }
    if (!(await confirm(tx('library.update_confirm').replace('{naam}', s.naam)))) return;
    let un = null;
    try {
      onlineBusy = s.id; onlinePct = 0; onlineFase = 'download';
      const { listen } = await import('@tauri-apps/api/event');
      un = await listen('jm-orgue:sampleset-download', (e) => {
        if (e.payload?.id === s.id) { onlinePct = e.payload.pct || 0; onlineFase = e.payload.fase || 'download'; }
      });
      const pad = await invoke('update_sampleset', { id: s.id, url: s.zip_url, doelMap: oudPad });
      gedownload = { ...gedownload, [s.id]: pad };
      try { localStorage.setItem('jm-orgue-gedownloade-sets', JSON.stringify(gedownload)); } catch (e) { /* geen opslag */ }
      gedownloadeVersies = { ...gedownloadeVersies, [s.id]: Number(s.versie) || 1 };
      try { localStorage.setItem('jm-orgue-gedownloade-set-versies', JSON.stringify(gedownloadeVersies)); } catch (e) { /* geen opslag */ }
      dispatch('scanFolder', pad);
    } catch (e) {
      if (!String(e).includes('[geannuleerd]')) {
        alert(`${tx('library.update_failed')}: ${e}`);
      }
    } finally {
      if (un) un();
      onlineBusy = null;
    }
  }

  // (De losse "Extern"-knop is vervallen: hij deed hetzelfde als "Map
  // scannen", en Hauptwerk- én GrandOrgue-sets komen gewoon binnen via de
  // .organ-knop hierboven.)

  async function exportOrganFile() {
    try {
      // First select source directory
      const sourceDir = await open({
        multiple: false,
        directory: true,
        title: tx('dialogs.export_source_folder_title')
      });
      if (!sourceDir) return;

      // Then select output file
      const { save } = await import('@tauri-apps/plugin-dialog');
      const outputPath = await save({
        title: tx('dialogs.export_organ_save_title'),
        defaultPath: 'orgel.organ',
        filters: [{ name: tx('dialogs.organ_definition'), extensions: ['organ'] }]
      });
      if (!outputPath) return;

      await invoke('export_organ_file', { directory: sourceDir, outputPath });
      alert(tx('dialogs.export_organ_success'));
    } catch (e) {
      console.error('Export failed:', e);
      alert(tx('dialogs.export_failed').replace('{error}', String(e)));
    }
  }


  // ==========================================
  // MIDI MAPPING functions
  // ==========================================

  // Reactieve lookup per divisie: de Kanaal/Transpose/bereik-controls moeten
  // bijwerken zodra mappings veranderen (na 'Leer' of handmatige keuze). Een kale
  // functie-aanroep in de template trackt `midiMappings` niet → verouderde weergave
  // (toont vaak "Alle" terwijl er wél een kanaal is) → speelt op alle klavieren.
  $: midiMapByDiv = Object.fromEntries((midiMappings || []).map(m => [m.division, m]));

  function getMidiChannel(divisionName) {
    const mapping = midiMappings.find(m => m.division === divisionName);
    return mapping?.channel ?? null;
  }

  function getTranspose(divisionName) {
    const mapping = midiMappings.find(m => m.division === divisionName);
    return mapping?.transpose ?? 0;
  }

  function getKeyboardRange(divisionName) {
    const mapping = midiMappings.find(m => m.division === divisionName);
    if (mapping && mapping.first_midi_note != null && mapping.last_midi_note != null) {
      return { first: mapping.first_midi_note, last: mapping.last_midi_note };
    }
    return null;
  }

  function midiToNoteName(midi) {
    const notes = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
    const octave = Math.floor(midi / 12) - 1;
    const note = notes[midi % 12];
    return `${note}${octave}`;
  }

  function setMidiChannel(divisionName, channel) {
    const transpose = getTranspose(divisionName);
    dispatch('setMidiMapping', { division: divisionName, channel, transpose });
  }

  function setTranspose(divisionName, transpose) {
    const channel = getMidiChannel(divisionName);
    dispatch('setMidiMapping', { division: divisionName, channel, transpose });
  }

  // Stapsgewijs klavier-inleren met echte terugkoppeling (popup):
  // stap 1 laagste toets → groen zodra herkend → stap 2 hoogste toets → klaar.
  let kbLearnBeurt = 0; // een geannuleerde beurt mag een nieuwe niet meer bijwerken
  let kbLearnModal = null; // { division, step: 1|2|'klaar'|'fout', first, msg }
  // Minimaal aantal halve tonen tussen de laagste en hoogste toets (0.9.28).
  // Vangt de valkuil af waarbij twee toetsen vlak bij elkaar als volledig
  // klavierbereik worden ingeleerd, waardoor maar een paar toetsen klinken.
  const MIN_KEY_RANGE = 12;
  const NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
  function noteName(n) { return NOTE_NAMES[n % 12] + (Math.floor(n / 12) - 1); }

  async function learnChannel(divisionName) {
    if (!midiConnected) {
      alert(tx('midi.connect_first'));
      return;
    }
    const beurt = ++kbLearnBeurt;
    learningDivision = divisionName;
    learningStep = 1;
    kbLearnModal = { division: divisionName, step: 1, first: null, msg: '' };
    try {
      const first = await invoke('learn_keyboard_note');
      if (beurt !== kbLearnBeurt) return; // geannuleerd
      if (!first) {
        kbLearnModal = { ...kbLearnModal, step: 'fout', msg: tx('learn.key_timeout_first') };
        return;
      }
      kbLearnModal = { ...kbLearnModal, step: 2, first: { channel: first[0], note: first[1] } };
      learningStep = 2;
      const second = await invoke('learn_keyboard_note');
      if (beurt !== kbLearnBeurt) return;
      if (!second) {
        kbLearnModal = { ...kbLearnModal, step: 'fout', msg: tx('learn.key_timeout_second') };
        return;
      }
      if (second[0] !== kbLearnModal.first.channel) {
        kbLearnModal = { ...kbLearnModal, step: 'fout',
          msg: tx('learn.key_channel_mismatch').replace('{second}', String(second[0] + 1)).replace('{first}', String(kbLearnModal.first.channel + 1)) };
        return;
      }
      // Guard (0.9.28): een te smal bereik betekent bijna altijd dat niet de
      // uiterste toetsen zijn ingedrukt; anders klinken maar een paar toetsen.
      if (Math.abs(second[1] - kbLearnModal.first.note) < MIN_KEY_RANGE) {
        kbLearnModal = { ...kbLearnModal, step: 'fout', msg: tx('learn.key_range_too_small') };
        return;
      }
      const res = await invoke('apply_learned_keyboard_range', {
        division: divisionName,
        channel: kbLearnModal.first.channel,
        low: kbLearnModal.first.note,
        high: second[1],
        firstSampleNote: 36,
      });
      kbLearnModal = { ...kbLearnModal, step: 'klaar',
        msg: tx('learn.key_result').replace('{low}', noteName(res.first_note)).replace('{high}', noteName(res.last_note)).replace('{channel}', String(res.channel + 1)) };
      dispatch('refreshMidiMappings');
      setTimeout(() => { if (beurt === kbLearnBeurt) closeKbLearn(); }, 2000);
    } catch (e) {
      if (beurt === kbLearnBeurt) kbLearnModal = { ...kbLearnModal, step: 'fout', msg: String(e) };
    } finally {
      if (beurt === kbLearnBeurt) { learningDivision = null; learningStep = 0; }
    }
  }

  function closeKbLearn() {
    kbLearnBeurt++;
    if (kbLearnModal?.step === 1 || kbLearnModal?.step === 2) stopToetsWachten();
    kbLearnModal = null;
    learningDivision = null;
    learningStep = 0;
  }

  export function onLearnComplete() {
    learningDivision = null;
    learningStep = 0;
  }

  // ==========================================
  // HELPERS
  // ==========================================

  // Library organs (loaded from backend)
  let libraryOrgans = [];
  let organImages = {}; // { [id]: base64_data_url }

  // Scroll met pijlknoppen in het bibliotheekscherm. Een touch-scherm heeft
  // geen muiswiel en een scrollbalk die je met de vinger pakt is smal; grote
  // pijlknoppen zijn duidelijker. Ze verschijnen pas als er meer kaarten zijn
  // dan er in het venster passen, en worden uitgeschakeld aan de rand.
  let libraryGridEl = null;
  let libraryOverflow = false;
  let libraryAtTop = true;
  let libraryAtBottom = false;

  function updateLibraryScrollState() {
    const el = libraryGridEl;
    if (!el) { libraryOverflow = false; libraryAtTop = true; libraryAtBottom = false; return; }
    // Rij-hoogte vast op (zichtbare hoogte − 2 × padding − 2 × gap) / 3, zodat
    // er exact 3 rijen tegelijk op het scherm staan. gap en padding komen uit
    // de echte stijl, dus een thema-wijziging werkt mee.
    const stijl = getComputedStyle(el);
    const gap = parseFloat(stijl.rowGap) || parseFloat(stijl.gap) || 16;
    const padTop = parseFloat(stijl.paddingTop) || 0;
    const padBot = parseFloat(stijl.paddingBottom) || 0;
    const binnen = el.clientHeight - padTop - padBot;
    if (binnen > 60) {
      const rijH = Math.max(120, Math.floor((binnen - 2 * gap) / 3));
      el.style.setProperty('--library-row-h', rijH + 'px');
    }
    const hoogte = el.clientHeight;
    const totaal = el.scrollHeight;
    const pos = el.scrollTop;
    libraryOverflow = totaal > hoogte + 2; // kleine speling tegen afrondingsruis
    libraryAtTop = pos <= 2;
    libraryAtBottom = pos + hoogte >= totaal - 2;
  }

  // Herbereken row-height + knopstatus bij vensterwijziging: een smaller venster
  // kiest de mobiele kolomregel en een korter venster heeft andere rij-hoogte.
  let libraryResizeObs = null;
  $: if (libraryGridEl && !libraryResizeObs) {
    libraryResizeObs = new ResizeObserver(() => updateLibraryScrollState());
    libraryResizeObs.observe(libraryGridEl);
  }
  onDestroy(() => { if (libraryResizeObs) libraryResizeObs.disconnect(); });

  function scrollLibrary(richting) {
    const el = libraryGridEl;
    if (!el) return;
    // ~80 % van de zichtbare hoogte per klik: ruim genoeg om echt vooruit te
    // komen, en overlap van één kaart zodat je je plek niet kwijtraakt.
    const stap = Math.max(120, Math.round(el.clientHeight * 0.8));
    el.scrollBy({ top: richting * stap, behavior: 'smooth' });
  }

  $: if (libraryGridEl && libraryOrgans) {
    // Na elke wijziging van de lijst de knoppen opnieuw beoordelen. tick()
    // zou netter zijn, maar een microtaak is genoeg omdat het grid in
    // dezelfde slag opnieuw wordt opgebouwd.
    Promise.resolve().then(updateLibraryScrollState);
  }

  // "bouwer · plaats" voor onder de naam op de kaart. Lege regel als er
  // niets zinnigs staat: een gescande sample-map heeft bouwer "Custom Samples"
  // en als plaats het mappad zelf.
  function cardSub(o) {
    const bouwer = (o?.builder && o.builder !== 'Custom Samples') ? o.builder : '';
    const plaats = (o?.location && o.location !== o.source_path) ? o.location : '';
    return [bouwer, plaats].filter(Boolean).join(' · ');
  }

  async function loadLibrary() {
    try {
      // Luisteraar vóór de eerste invoke, zodat de melding van de
      // achtergrondopfris nooit gemist wordt.
      if (!libraryUpdatedListener) {
        libraryUpdatedListener = listen('jm-orgue:library-updated', () => { if (showOrganBrowser) loadLibrary(); })
          .catch(() => null);
      }
      await libraryUpdatedListener;
      libraryOrgans = await invoke('get_organ_library');
      bibliotheekGeladen = true;
      laadOnlineInstelling();
      // Afbeelding per orgel; de backend gebruikt de opgeslagen afbeelding en
      // zoekt alleen als er nog nooit (met deze zoekversie) gezocht is.
      for (const organ of libraryOrgans) {
        if (!organImages[organ.id]) {
          invoke('get_organ_image', { id: organ.id }).then(img => {
            if (img) {
              organImages[organ.id] = img;
              organImages = organImages; // trigger reactivity
            }
          }).catch(() => {});
        }
      }
      // Online-lijst pas ná de bibliotheek: het "al geïnstalleerd"-filter leest
      // libraryOrgans, en als losse reactive statement was die volgorde toeval.
      if (!secondary) refreshOnlineSets();
    } catch (e) {
      console.error('Failed to load organ library:', e);
      // Ook dán de splash vrijgeven: zonder bibliotheek komt refreshOnlineSets
      // niet aan bod en zou de opstart op de time-out moeten wachten.
      meldOnlineSetsKlaar();
    }
  }

  // Online zoeken naar orgelfoto (0.8.74): opt-in. Standaard uit.
  let onlineImageSearchEnabled = false;
  async function laadOnlineInstelling() {
    try { onlineImageSearchEnabled = await invoke('get_online_image_search_enabled'); } catch (e) {}
  }
  async function toggleOnlineImageSearch(v) {
    onlineImageSearchEnabled = v;
    try { await invoke('set_online_image_search_enabled', { enabled: v }); } catch (e) { console.error(e); }
  }
  // Modale voorvertoning: hit-lijst, bezig-vlag, foutmelding.
  let onlineZoekModal = null;      // { organ, hits, busy, error }
  let onlineZoekTerm = '';
  // Zoekvelden (0.9.38): kerk, plaats en bouwer zoals ze uit de definitie
  // en de meegeleverde teksten komen, bewerkbaar in het zoekvenster.
  let onlineVelden = { kerk: '', plaats: '', bouwer: '' };
  async function zoekOnline(organ, args) {
    onlineZoekModal = { organ, hits: [], busy: true, error: null };
    try {
      const hits = await invoke('search_online_image', { id: organ.id, ...args });
      if (onlineZoekModal && onlineZoekModal.organ.id === organ.id) {
        onlineZoekModal = { organ, hits, busy: false, error: hits.length === 0 ? tx('library.online_none') : null };
      }
    } catch (err) {
      if (onlineZoekModal) onlineZoekModal = { organ, hits: [], busy: false, error: String(err) };
    }
  }
  // Zelf een zoekterm opgeven (0.8.92): wanneer de set te weinig gegevens
  // heeft (naam/bouwer/plaats), zoekt dit rechtstreeks op wat je intypt.
  async function onlineZoekenMetTerm() {
    if (!onlineZoekModal || !onlineZoekTerm.trim()) return;
    await zoekOnline(onlineZoekModal.organ, { query: onlineZoekTerm.trim() });
  }
  async function onlineZoekenMetVelden() {
    if (!onlineZoekModal) return;
    await zoekOnline(onlineZoekModal.organ, { velden: { ...onlineVelden } });
  }
  async function onlineZoeken(e, organ) {
    e.stopPropagation();
    onlineVelden = { kerk: '', plaats: '', bouwer: '' };
    onlineZoekModal = { organ, hits: [], busy: true, error: null };
    try {
      const v = await invoke('online_zoekvelden', { id: organ.id });
      if (onlineZoekModal && onlineZoekModal.organ.id === organ.id) onlineVelden = v;
    } catch (err) { console.error(err); }
    await zoekOnline(organ, {});
  }
  async function kiesOnlineHit(hit) {
    const organ = onlineZoekModal.organ;
    onlineZoekModal = { ...onlineZoekModal, busy: true };
    try {
      await invoke('apply_online_image', { id: organ.id, hit });
      delete organImages[organ.id];
      organImages = organImages;
      onlineZoekModal = null;
      await loadLibrary();
    } catch (err) {
      onlineZoekModal = { ...onlineZoekModal, busy: false, error: String(err) };
    }
  }
  function sluitOnlineModal() { onlineZoekModal = null; }

  // Handmatig een foto van het orgel kiezen (bibliotheekkaart). De backend
  // kopieert het bestand naar de app-datamap en zet image_manual, zodat
  // automatisch zoeken de keuze niet overschrijft.
  async function chooseOrganImage(e, organ) {
    e.stopPropagation();
    try {
      const gekozen = await open({
        multiple: false,
        title: tx('library.choose_image_title'),
        filters: [{ name: tx('dialogs.image_filter'), extensions: ['jpg', 'jpeg', 'png', 'bmp', 'webp'] }],
      });
      if (!gekozen) return;
      await invoke('set_organ_image', { id: organ.id, path: gekozen });
      delete organImages[organ.id];
      organImages = organImages;
      await loadLibrary();
    } catch (err) {
      console.error('Afbeelding instellen mislukt:', err);
      alert(`${tx('library.image_failed')}: ${err}`);
    }
  }

  // Terug naar automatisch zoeken (wist de handmatige keuze).
  async function autoOrganImage(e, organ) {
    e.stopPropagation();
    try {
      await invoke('set_organ_image', { id: organ.id, path: null });
      delete organImages[organ.id];
      organImages = organImages;
      await loadLibrary();
    } catch (err) {
      console.error('Automatisch zoeken mislukt:', err);
      alert(`${tx('library.image_failed')}: ${err}`);
    }
  }

  // Afbeelding verversen door 3 s op de kaart gedrukt te houden (0.8.81).
  // Werkt ook bij een al automatisch gevonden foto: set_organ_image met
  // path=null zet image_searched op None, dus de volgende scan zoekt
  // opnieuw. Toont kort een hint over wat er gebeurt zodra de timer
  // afgaat (anders is de klik "verdwenen"). Alleen in de bibliotheek,
  // niet op panelen; de kaart-click (orgel laden) wordt vlak voor het
  // vuren onderschept via een vlag die de kaart-handler bekijkt.
  let imageRefreshTimers = {};
  let imageRefreshFired = {};
  const IMAGE_REFRESH_HOLD_MS = 3000;
  function startRefreshImage(e, organ) {
    if (simpleMode) return;
    // Alleen primaire muisknop of touch — rechter-klik niet.
    if (e.button != null && e.button !== 0) return;
    // Pointerdown op een actieknop (foto kiezen, verwijderen, …) is géén
    // vast-houden-op-de-kaart.
    const t = e.target;
    if (t && t.closest && (t.closest('.library-card-btn') || t.closest('.library-card-pick')
      || t.closest('.library-card-credit') || t.closest('a'))) {
      return;
    }
    const id = organ.id;
    imageRefreshFired[id] = false;
    clearTimeout(imageRefreshTimers[id]);
    imageRefreshTimers[id] = setTimeout(async () => {
      imageRefreshFired[id] = true;
      try {
        await invoke('set_organ_image', { id, path: null });
        delete organImages[id];
        organImages = organImages;
        await loadLibrary();
      } catch (err) {
        console.error('Afbeelding verversen mislukt:', err);
      }
    }, IMAGE_REFRESH_HOLD_MS);
  }
  function cancelRefreshImage(organ) {
    clearTimeout(imageRefreshTimers[organ.id]);
  }
  function clickFiredByRefresh(organ) {
    // Terug true: de kaart-click moet dit niet als "laden" interpreteren.
    const was = !!imageRefreshFired[organ.id];
    imageRefreshFired[organ.id] = false;
    return was;
  }

  async function removeFromLibrary(e, id) {
    e.stopPropagation();
    try {
      await invoke('remove_from_library', { id });
      libraryOrgans = libraryOrgans.filter(o => o.id !== id);
      delete organImages[id];
      organImages = organImages;
    } catch (e) {
      console.error('Failed to remove from library:', e);
    }
  }

  function loadLibraryOrgan(organ) {
    if (organ.source_type === 'organ_file') {
      dispatch('loadOrgan', organ.source_path);
    } else {
      dispatch('scanFolder', organ.source_path);
    }
  }

  // De registergroep (grond/vul/tong/overig) en de pijpfamilie komen sinds
  // 0.7.69 uit de backend (StopDto.groep/familie, meertalig); de oude
  // Nederlandse naamlijst getStopClass is weg. Het demo-orgel heeft geen
  // groep en krijgt 'overig' (geen tint).

  function formatPitch(feet) {
    if (!feet || feet === 0) return '';
    if (feet === Math.floor(feet)) return `${feet}'`;
    if (Math.abs(feet - 2.666) < 0.01) return "2\u2154'";
    if (Math.abs(feet - 5.333) < 0.01) return "5\u2153'";
    if (Math.abs(feet - 1.333) < 0.01) return "1\u2153'";
    if (Math.abs(feet - 1.6) < 0.01) return "1\u2157'";
    return `${feet}'`;
  }

  // Strip pitch from stop name to avoid double display
  function cleanStopName(stop) {
    let name = stop.name;
    if (stop.pitch_feet && stop.pitch_feet > 0) {
      const pitchStr = formatPitch(stop.pitch_feet);
      if (pitchStr) {
        // Remove trailing pitch like " 8'" or " 16'"
        const suffix1 = ' ' + pitchStr;
        const suffix2 = pitchStr;
        if (name.endsWith(suffix1)) {
          name = name.slice(0, -suffix1.length).trim();
        } else if (name.endsWith(suffix2)) {
          name = name.slice(0, -suffix2.length).trim();
        }
      }
    }
    if (stop.pitch) {
      const suffix1 = ' ' + stop.pitch;
      const suffix2 = stop.pitch;
      if (name.endsWith(suffix1)) {
        name = name.slice(0, -suffix1.length).trim();
      } else if (name.endsWith(suffix2)) {
        name = name.slice(0, -suffix2.length).trim();
      }
    }
    return name || stop.name;
  }

  // Auto-shrink font for long names
  // Lange namen moeten krimpen om op de knop te passen. Als FACTOR, niet als
  // vaste rem-waarde: anders overrulet dit de lettergrootte die de gebruiker
  // in Sfeer & Layout heeft gekozen. styles.css rekent er --stop-font-size mee.
  function stopNameStyle(name) {
    const len = name.length;
    if (len <= 12) return '';
    if (len <= 16) return '--name-fit: 0.85;';
    if (len <= 20) return '--name-fit: 0.75;';
    return '--name-fit: 0.65;';
  }

  const demoOrgan = {
    name: "Demo Orgel",
    builder: "Virtueel",
    location: "Uw Computer",
    divisions: [
      {
        name: "Hoofdwerk",
        display_name: "Hoofdwerk (I)",
        stops: [
          { id: "hw-prestant8", name: "Prestant", pitch_feet: 8, drawn: true },
          { id: "hw-roerfluit8", name: "Roerfluit", pitch_feet: 8, drawn: false },
          { id: "hw-octaaf4", name: "Octaaf", pitch_feet: 4, drawn: true },
          { id: "hw-mixtuur", name: "Mixtuur IV", pitch_feet: 2, drawn: false },
          { id: "hw-trompet8", name: "Trompet", pitch_feet: 8, drawn: false },
        ]
      },
      {
        name: "Positief",
        display_name: "Positief (II)",
        stops: [
          { id: "pos-holpijp8", name: "Holpijp", pitch_feet: 8, drawn: true },
          { id: "pos-fluit4", name: "Fluit", pitch_feet: 4, drawn: false },
          { id: "pos-nasard3", name: "Nasard", pitch_feet: 2.666, drawn: false },
          { id: "pos-kromhoorn8", name: "Kromhoorn", pitch_feet: 8, drawn: false },
        ]
      },
      {
        name: "Pedaal",
        display_name: "Pedaal",
        stops: [
          { id: "ped-subbas16", name: "Subbas", pitch_feet: 16, drawn: false },
          { id: "ped-octaaf8", name: "Octaaf", pitch_feet: 8, drawn: false },
          { id: "ped-bazuin16", name: "Bazuin", pitch_feet: 16, drawn: false },
        ]
      }
    ]
  };

  // Coupler MIDI learn context menu
  let couplerContextMenu = null;
  let couplerMidiBindings = {};

  // Stop MIDI learn context menu
  let stopContextMenu = null;
  let stopMidiBindings = {};

  // (Contextmenu openen loopt via use:midiLearn → show...At; één mechanisme
  //  voor rechtermuis én touch long-press.)
  function showCouplerContextMenuAt(actionCode) {
    couplerContextMenu = {
      x: Math.round(window.innerWidth / 2 - 80),
      y: Math.round(window.innerHeight / 2 - 40),
      action: actionCode,
    };
  }

  function closeCouplerContextMenu() {
    couplerContextMenu = null;
  }

  async function learnCouplerMidi(actionCode) {
    couplerContextMenu = null;
    const count = couplerMidiBindings[actionCode] || 0;
    if (count >= 4) {
      alert(tx('alerts.max_midi_signals'));
      return;
    }
    try {
      const result = await invoke('learn_preset_binding', { presetNum: actionCode });
      if (result) {
        couplerMidiBindings[actionCode] = (couplerMidiBindings[actionCode] || 0) + 1;
        couplerMidiBindings = couplerMidiBindings;
        refreshMidiBindingsFull();
      }
    } catch (e) {
      console.error('Coupler MIDI learn failed:', e);
    }
  }

  async function clearCouplerMidi(actionCode) {
    couplerContextMenu = null;
    try {
      await invoke('clear_preset_binding', { presetNum: actionCode });
      couplerMidiBindings[actionCode] = 0;
      couplerMidiBindings = couplerMidiBindings;
    } catch (e) {
      console.error('Failed to clear coupler MIDI:', e);
    }
  }

  $: midiActions = midiActionTargets(displayOrgan);

  // Load coupler MIDI binding counts
  async function loadCouplerMidiCounts() {
    try {
      const bindings = await invoke('get_preset_bindings');
      couplerMidiBindings = {};
      stopMidiBindings = {};
      for (const b of bindings) {
        if (midiActions.get(b.preset_num)?.kind === 'stop') {
          stopMidiBindings[b.preset_num] = (stopMidiBindings[b.preset_num] || 0) + 1;
        } else if (midiActions.get(b.preset_num)?.kind === 'coupler') {
          couplerMidiBindings[b.preset_num] = (couplerMidiBindings[b.preset_num] || 0) + 1;
        }
      }
    } catch (e) { /* ignore */ }
  }

  // Stop MIDI learn functions
  function showStopContextMenuAt(actionCode) {
    stopContextMenu = {
      x: Math.round(window.innerWidth / 2 - 80),
      y: Math.round(window.innerHeight / 2 - 40),
      action: actionCode,
    };
  }

  function closeStopContextMenu() {
    stopContextMenu = null;
  }

  async function learnStopMidi(actionCode) {
    stopContextMenu = null;
    const count = stopMidiBindings[actionCode] || 0;
    if (count >= 4) {
      alert(tx('alerts.max_midi_signals'));
      return;
    }
    try {
      const result = await invoke('learn_preset_binding', { presetNum: actionCode });
      if (result) {
        stopMidiBindings[actionCode] = (stopMidiBindings[actionCode] || 0) + 1;
        stopMidiBindings = stopMidiBindings;
        refreshMidiBindingsFull();
      }
    } catch (e) {
      console.error('Stop MIDI learn failed:', e);
    }
  }

  async function clearStopMidi(actionCode) {
    stopContextMenu = null;
    try {
      await invoke('clear_preset_binding', { presetNum: actionCode });
      stopMidiBindings[actionCode] = 0;
      stopMidiBindings = stopMidiBindings;
    } catch (e) {
      console.error('Failed to clear stop MIDI:', e);
    }
  }

  // ===== Centrale MIDI-koppelingen-editor (Orgel-instellingen) =====
  // Toont ALLE actie-koppelingen (setzer, functies, tremulanten, koppels,
  // registers) met hun structurele velden, en laat ze handmatig toevoegen,
  // aanpassen en per stuk verwijderen — naast het bestaande inleren.
  let midiBindingsFull = [];
  let midiBindingsError = '';
  let newBinding = { code: '', type: 'cc', channel: '', number: 0, value: 64 };

  async function refreshMidiBindingsFull() {
    try {
      midiBindingsFull = await invoke('get_preset_bindings_full');
      recountBindingCounters();
    } catch (e) { /* stil: geen bindings beschikbaar */ }
  }

  function applyBindingsFull(list) {
    midiBindingsFull = list;
    midiBindingsError = '';
    recountBindingCounters();
  }

  // Houd de losse tellers ('MIDI n/4' op knoppen) in sync met de centrale lijst.
  function recountBindingCounters() {
    const stops = {}, couplers = {}, trems = {}, globs = {};
    for (const b of midiBindingsFull) {
      if (midiActions.get(b.preset_num)?.kind === 'stop') stops[b.preset_num] = (stops[b.preset_num] || 0) + 1;
      else if (midiActions.get(b.preset_num)?.kind === 'coupler') couplers[b.preset_num] = (couplers[b.preset_num] || 0) + 1;
      else if (b.preset_num >= ACTION_TREM_LFO_BASE && b.preset_num < ACTION_TREM_LFO_BASE + 16) trems[b.preset_num] = (trems[b.preset_num] || 0) + 1;
      else if (b.preset_num >= 40 && b.preset_num < 100) globs[b.preset_num] = (globs[b.preset_num] || 0) + 1;
    }
    stopMidiBindings = stops;
    couplerMidiBindings = couplers;
    tremLfoMidiBindings = trems;
    globalMidiBindings = globs;
  }

  // Rijen met per-actie-index: nodig om precies één binding te kunnen
  // bewerken/verwijderen wanneer een actie er meerdere heeft (max 4).
  $: midiBindingRows = (() => {
    const seen = {};
    return [...midiBindingsFull]
      .sort((a, b) => a.preset_num - b.preset_num)
      .map(b => {
        const idx = (seen[b.preset_num] = (seen[b.preset_num] ?? -1) + 1);
        return { ...b, idx };
      });
  })();

  function midiActionLabel(code, _t = $t) {
    const target = midiActions.get(code);
    if (target?.kind === 'stop') {
      const { item: stop, division } = target;
      return _t('bindings.stop_label').replace('{name}', `${stop.name}${metRegel(stop)}`).replace('{division}', division.display_name || division.name);
    }
    if (target?.kind === 'coupler') return _t('bindings.coupler_label').replace('{name}', target.item.name.replace(/\n/g, ' '));
    if (target?.kind === 'piston') return `piston ${target.item.label || target.item.naam || target.item.index}`;
    if (code >= ACTION_TREM_LFO_BASE && code < ACTION_TREM_LFO_BASE + 16) {
      const d = displayOrgan?.divisions?.[code - ACTION_TREM_LFO_BASE];
      const divName = d ? (d.display_name || d.name) : _t('bindings.division_n').replace('{n}', String(code - ACTION_TREM_LFO_BASE + 1));
      return _t('bindings.tremulant_label').replace('{name}', divName);
    }
    const vast = {
      10: _t('bindings.setzer_set'), 11: _t('bindings.setzer_gc'), 12: _t('bindings.setzer_prev'), 13: _t('bindings.setzer_next'),
      14: _t('bindings.setzer_minus_10'), 15: _t('bindings.setzer_plus_10'),
      40: _t('pistons.eq_toggle'), 41: _t('pistons.crescendo_toggle'), 42: _t('pistons.shutdown'),
      43: _t('pistons.audio_profile'),
      44: _t('pistons.output_eq_toggle'),
    };
    if (vast[code] != null) return vast[code];
    if (code <= 9) return _t('bindings.setzer_button').replace('{n}', String(code));
    if (code >= 16 && code <= 23) return _t('bindings.setzer_memory').replace('{n}', String(code - 15));
    return _t('bindings.action_n').replace('{n}', String(code));
  }

  // Alle mogelijke doelen voor een nieuwe koppeling, gegroepeerd voor de select.
  $: bindingTargets = (() => {
    const functies = [];
    for (let i = 0; i <= 23; i++) functies.push({ code: i, label: midiActionLabel(i) });
    for (const c of [40, 41, 42, 43]) functies.push({ code: c, label: midiActionLabel(c) });
    const trems = (displayOrgan?.divisions || []).map((d, i) => ({
      code: ACTION_TREM_LFO_BASE + i,
      label: `${d.display_name || d.name}`,
    }));
    const koppels = (displayOrgan?.couplers || []).map(c => ({
      code: c.midi_action_code,
      label: c.name.replace(/\n/g, ' '),
    }));
    const registers = [];
    for (const d of displayOrgan?.divisions || []) {
      for (const s of d.stops || []) {
        if (s.midi_action_code) {
          registers.push({ code: s.midi_action_code, label: `${s.name}${metRegel(s)} (${d.display_name || d.name})` });
        }
      }
    }
    // Shortcutpistons (CODM): ze bedienen een bestaand register/koppel/tremulant,
    // dus komen hier met hun eigen MIDI-code en een label dat aangeeft WAAR de
    // piston aan bindt: "piston <naam> → <doelnaam>". Het doel staat al in de
    // lijst erboven; hier voegt de piston alleen een extra bediening toe.
    const vindDoelNaam = (p) => {
      if (p.doel === 'stop') {
        for (const d of displayOrgan?.divisions || []) {
          const s = (d.stops || []).find(s => s.id === p.doel_id);
          if (s) return s.name;
        }
      } else if (p.doel === 'koppel') {
        const c = (displayOrgan?.couplers || []).find(c => c.id === p.doel_id);
        if (c) return c.name.replace(/\n/g, ' ');
      }
      return p.doel_id;
    };
    const pistonLabel = (p) => {
      // Korte piston-benaming: label uit de set (bv. "G/P") of de naam.
      const kort = (p.label || '').trim() || (p.naam || '').trim() || '?';
      return `piston ${kort} → ${vindDoelNaam(p)}`.replace(/\n/g, ' ');
    };
    const pistons = (displayOrgan?.schakelaars?.pistons || [])
      .filter(p => p.midi_action_code)
      .map(p => ({ code: p.midi_action_code, label: pistonLabel(p) }));
    return { functies, trems, koppels, registers, pistons };
  })();

  function bindingNumber(b) {
    if (b.trigger_type === 'note') return b.note;
    if (b.trigger_type === 'cc' || b.trigger_type === 'ccbit') return b.controller;
    if (b.trigger_type === 'sysex') return 0;
    return b.program;
  }

  function buildSavedBinding(presetNum, type, channelDisplay, number, value, sysexHex) {
    const ch = (channelDisplay === '' || channelDisplay == null) ? null : Math.max(1, Math.min(16, channelDisplay | 0)) - 1;
    const num = Math.max(0, Math.min(127, number | 0));
    const b = { preset_num: presetNum, trigger_type: type, note: null, channel: null, controller: null, value: null, program: null, sysex_hex: null, bit: null };
    if (type === 'note') b.note = num;
    else if (type === 'cc') { b.channel = ch; b.controller = num; b.value = Math.max(0, Math.min(127, value | 0)); }
    else if (type === 'ccbit') { b.channel = ch; b.controller = num; b.bit = Math.max(0, Math.min(6, value | 0)); }
    else if (type === 'sysex') { b.sysex_hex = sysexHex ?? ''; }
    else { b.channel = ch; b.program = num; }
    return b;
  }

  async function updateBindingRow(row, patch = {}) {
    const type = patch.type ?? row.trigger_type;
    const chDisp = patch.channel !== undefined ? patch.channel : (row.channel != null ? row.channel + 1 : '');
    const num = patch.number !== undefined ? patch.number : (bindingNumber(row) ?? 0);
    // Bij een bitveld staat het bitnummer in dezelfde kolom als de CC-drempel.
    const val = patch.value !== undefined ? patch.value
      : (type === 'ccbit' ? (row.bit ?? 0) : (row.value ?? 64));
    const hex = patch.sysexHex !== undefined ? patch.sysexHex : (row.sysex_hex ?? '');
    const binding = buildSavedBinding(row.preset_num, type, chDisp, num, val, hex);
    try {
      applyBindingsFull(await invoke('update_preset_binding', { presetNum: row.preset_num, index: row.idx, binding }));
    } catch (e) {
      midiBindingsError = String(e);
      await refreshMidiBindingsFull();
    }
  }

  async function removeBindingRow(row) {
    try {
      applyBindingsFull(await invoke('remove_preset_binding', { presetNum: row.preset_num, index: row.idx }));
    } catch (e) {
      midiBindingsError = String(e);
      await refreshMidiBindingsFull();
    }
  }

  async function addNewBindingUI() {
    if (newBinding.code === '' || newBinding.code == null) {
      midiBindingsError = tx('bindings.choose_target_first');
      return;
    }
    const binding = buildSavedBinding(parseInt(newBinding.code), newBinding.type, newBinding.channel, newBinding.number, newBinding.value);
    try {
      applyBindingsFull(await invoke('add_preset_binding_manual', { binding }));
    } catch (e) {
      midiBindingsError = String(e);
    }
  }

  // Close context menus on click
  function handleGlobalClick() {
    closeCouplerContextMenu();
    closeStopContextMenu();
  }

  $: if (organInfo) { loadCouplerMidiCounts(); loadSwellBindings(); }

  // Stop order per division (drag & drop sorting)
  let stopOrder = {}; // { divisionName: [stopId1, stopId2, ...] }
  // Pointer-based slepen van de sorteerlijst-rijen. Géén HTML5 draggable:
  // native drag-and-drop toont in WebView2 een verbodsteken en dropt nooit.
  let sortDrag = null; // { div, fromIdx, startX, startY, active, overIdx }

  function loadStopOrder() {
    if (!organInfo) return;
    try {
      const key = `jm-orgue-stop-order-${organInfo.id || 'default'}`;
      const saved = localStorage.getItem(key);
      if (saved) stopOrder = JSON.parse(saved);
      else stopOrder = {};
    } catch (e) { stopOrder = {}; }
  }

  function saveStopOrder() {
    if (!organInfo) return;
    const key = `jm-orgue-stop-order-${organInfo.id || 'default'}`;
    localStorage.setItem(key, JSON.stringify(stopOrder));
    // Pas ná de Svelte-update publiceren: publishRemoteLayout leest de volgorde
    // uit displayOrgan, en dat is vlak na een mutatie van stopOrder nog de
    // vorige waarde — de afstandsbediening liep daardoor precies één
    // verplaatsing achter.
    tick().then(publishRemoteLayout);
  }

  // Kleurgroep-override per register (0.9.29): de registertint (grond/vul/tong)
  // komt uit de naam-heuristiek in de backend, die bij een enkele naam niet
  // klopt — bijvoorbeeld een Violoncello die op dít orgel een tongwerk is, of
  // een afwijkende Cornetto. Hiermee corrigeert de gebruiker de tint per
  // register. Puur visueel: de klank en de windberekening veranderen niet.
  // Per orgel bewaard, net als de registervolgorde.
  let stopGroupOverride = {}; // { stopId: 'grond' | 'vul' | 'tong' }

  function stopGroupKey() {
    return `jm-orgue-stop-group-${(organInfo && organInfo.id) || 'default'}`;
  }
  function loadStopGroupOverride() {
    if (!organInfo) { stopGroupOverride = {}; return; }
    try {
      const saved = localStorage.getItem(stopGroupKey());
      stopGroupOverride = saved ? JSON.parse(saved) : {};
    } catch (e) { stopGroupOverride = {}; }
  }
  function saveStopGroupOverride() {
    if (!organInfo) return;
    try { localStorage.setItem(stopGroupKey(), JSON.stringify(stopGroupOverride)); } catch (e) {}
  }
  function setStopGroup(stopId, groep) {
    if (!groep || groep === 'auto') delete stopGroupOverride[stopId];
    else stopGroupOverride[stopId] = groep;
    stopGroupOverride = stopGroupOverride; // reactiviteit
    saveStopGroupOverride();
  }

  function sortStops(stops, divName) {
    const order = stopOrder[divName];
    if (!order || order.length === 0) return stops;
    const indexed = new Map(stops.map(s => [s.id, s]));
    const sorted = [];
    for (const id of order) {
      if (indexed.has(id)) { sorted.push(indexed.get(id)); indexed.delete(id); }
    }
    // Append any stops not in the saved order (new stops)
    for (const s of indexed.values()) sorted.push(s);
    return sorted;
  }

  function sortByPitch(divName, stops) {
    const pitchVal = (s) => {
      if (s.mengwerk && !(s.pitch || '').trim()) return 1; // mengwerk: hoog
      const m = s.pitch?.match(/(\d+)/);
      return m ? parseInt(m[1]) : 8;
    };
    stopOrder[divName] = [...stops].sort((a, b) => pitchVal(b) - pitchVal(a)).map(s => s.id);
    stopOrder = stopOrder;
    saveStopOrder();
  }

  function sortByFamily(divName, stops) {
    // Op de pijpfamilie uit de backend (0.7.69, meertalig): principalen,
    // fluiten en gedekten, strijkers, mengwerken, tongwerken, overig.
    const RANG = { principaal: 0, fluit: 1, gedekt: 1, strijker: 2, mixtuur: 3, tongwerk: 4 };
    const familyOrder = (s) => (s.groep === 'overig' ? 5 : (RANG[s.familie] ?? 2));
    stopOrder[divName] = [...stops].sort((a, b) => familyOrder(a) - familyOrder(b)).map(s => s.id);
    stopOrder = stopOrder;
    saveStopOrder();
  }

  function resetOrder(divName) {
    delete stopOrder[divName];
    delete stopOrder[koppelSleutel(divName)];
    stopOrder = stopOrder;
    saveStopOrder();
  }

  function sortPointerDown(e, divName, idx) {
    // ▲▼-knoppen in de rij blijven gewoon klikbaar.
    if (e.target.closest('button')) return;
    // Muis: alleen linkermuisknop. Touch/pen: alleen via het ☰-handvat
    // (touch-action: none op het handvat voorkomt scroll-conflict).
    const onHandle = !!e.target.closest('.sort-handle');
    if (e.pointerType === 'mouse' ? e.button !== 0 : !onHandle) return;
    sortDrag = { div: divName, fromIdx: idx, startX: e.clientX, startY: e.clientY, active: false, overIdx: null };
    window.addEventListener('pointermove', sortPointerMove);
    window.addEventListener('pointerup', sortPointerUp);
    window.addEventListener('pointercancel', sortPointerUp);
  }

  function sortPointerMove(e) {
    if (!sortDrag) return;
    if (!sortDrag.active) {
      if (Math.hypot(e.clientX - sortDrag.startX, e.clientY - sortDrag.startY) < KNOB_DRAG_THRESHOLD_PX) return;
      sortDrag.active = true;
    }
    const el = document.elementFromPoint(e.clientX, e.clientY);
    const hit = el && el.closest ? el.closest('[data-sort-div]') : null;
    sortDrag.overIdx = (hit && hit.dataset.sortDiv === sortDrag.div)
      ? parseInt(hit.dataset.sortIdx, 10)
      : null;
    sortDrag = sortDrag; // reactieve update voor de visuele feedback
  }

  function sortPointerUp(e) {
    window.removeEventListener('pointermove', sortPointerMove);
    window.removeEventListener('pointerup', sortPointerUp);
    window.removeEventListener('pointercancel', sortPointerUp);
    const d = sortDrag;
    sortDrag = null;
    if (!d || !d.active || e.type === 'pointercancel') return;
    if (d.overIdx === null || Number.isNaN(d.overIdx) || d.overIdx === d.fromIdx) return;
    reorderStop(d.div, d.fromIdx, d.overIdx);
  }
  // De tremulantknop van een werk is een groep van één: hij veegt mee, maar heeft geen eigen volgorde.
  const TREM_GROEP = 'tremulant:';
  // De knoppen van een groep zoals ze op het scherm staan: de registers van een divisie, of (sleutel 'koppels:…')
  // de zichtbare koppels van een klavier. Vegen, verslepen en de sorteerlijst werken hiermee voor beide gelijk.
  function knoppenVan(groep) {
    const organ = displayOrgan || organInfo || demoOrgan;
    if (groep.startsWith(TREM_GROEP)) {
      const divisie = organ?.divisions?.find(d => TREM_GROEP + d.name === groep);
      return divisie ? [{ id: groep, active: tremActive[divisie.name] === true, tremulantVan: divisie }] : [];
    }
    if (groep.startsWith(BORD_GROEP)) {
      // Een knop op het eigen bord. Het bord kan ook koppels dragen die in de koppelbalk verborgen zijn.
      const is = (kind, id) => bordSleutel(kind, id) === groep;
      const divisie = organ?.divisions?.find(d => is('tremulant', d.name));
      if (divisie) return knoppenVan(TREM_GROEP + divisie.name);
      return (isKoppelGroep(groep) ? (organ?.couplers || []).filter(c => is('coupler', c.id))
        : (organ?.divisions || []).flatMap(d => d.stops || []).filter(s => is('stop', s.id))).slice(0, 1);
    }
    if (!isKoppelSleutel(groep)) return organ?.divisions?.find(d => d.name === groep)?.stops || [];
    return koppelsVanGroep(organ?.couplers, visibleCouplers, groep.slice(koppelSleutel('').length), couplerPlacement, stopOrder);
  }

  // Reliable reorder via up/down buttons (works on touch and mouse, unlike
  // native HTML5 drag-and-drop which doesn't fire on touch screens).
  function moveStop(divName, fromIdx, delta) {
    const order = knoppenVan(divName).map(s => s.id);
    const toIdx = fromIdx + delta;
    if (toIdx < 0 || toIdx >= order.length) return;
    const [item] = order.splice(fromIdx, 1);
    order.splice(toIdx, 0, item);
    stopOrder[divName] = order;
    stopOrder = stopOrder;
    saveStopOrder();
  }

  // Herordenen op basis van de GETOONDE volgorde (displayOrgan) zodat de indices
  // altijd kloppen met wat de gebruiker ziet (en de bewaarde volgorde compleet is).
  // Gedeeld door de sorteerlijst (Instellingen) én het pointer-slepen op het orgelscherm.
  function reorderStop(divName, fromIdx, toIdx) {
    const order = knoppenVan(divName).map(s => s.id);
    const [item] = order.splice(fromIdx, 1);
    order.splice(toIdx, 0, item);
    stopOrder[divName] = order;
    stopOrder = stopOrder;
    saveStopOrder();
  }

  // --- Registerknoppen verslepen op het orgelscherm zelf (alleen met de muis) ---
  // Pointer-events i.p.v. HTML5 draggable: native drag-and-drop is onbetrouwbaar
  // in WebView2 (daarom bestaan de ▲▼-knoppen hierboven). Een drempel van 8px
  // zorgt dat een gewone klik het register blijft togglen; rechtsklik en
  // touch-long-press blijven van use:midiLearn (touch wordt hier genegeerd).
  const KNOB_DRAG_THRESHOLD_PX = 8;
  let knobDrag = null;           // { div, fromIdx, startX, startY, active, overIdx }
  let knobDragJustEnded = false; // onderdrukt de click die direct op een sleep volgt

  // Twee sleepmodi (feedback professionele tester, GrandOrgue/Hauptwerk-
  // conventie): gewoon slepen "schildert" registers aan of uit — de stand van
  // de eerste knop bepaalt of de knoppen eronder AAN of UIT gaan. Alleen
  // Shift+slepen hersorteert nog (de sorteerlijst in Instellingen blijft).
  function knobPointerDown(e, divName, idx) {
    // Muis: alleen de linkerknop. Vinger en pen doen mee, zodat je op een
    // aanraakscherm net zo over de registers kunt vegen als met de muis.
    // Herschikken blijft muis-met-Shift — een aanraakscherm heeft geen Shift.
    if (e.pointerType === 'mouse' ? e.button !== 0 : !['touch', 'pen'].includes(e.pointerType)) return;
    const mode = (!simpleMode && e.pointerType === 'mouse' && e.shiftKey) ? 'reorder' : 'paint';
    const first = knoppenVan(divName)[idx];
    // 0.8.78: registerklik al bij pointerdown versturen (100-200 ms eerder dan
    // on:click, dat pas na pointerup komt). Geen echo-klik achteraf: on:click
    // slaat `play_stop_click_now` nu over.
    if (mode === 'paint' && first && !first.__toy && first.internal_stop_id) {
      invoke('play_stop_click_now', { internalStopId: first.internal_stop_id, isAttack: !first.drawn }).catch(() => {});
    }
    knobDrag = {
      div: divName, fromIdx: idx, startX: e.clientX, startY: e.clientY, active: false, overIdx: null,
      mode, target: first ? !knopStaatAan(divName, first) : true, painted: new Set(),
    };
    // Pointer capture: ook buiten de knop (en het venster) blijven events binnenkomen.
    try { e.currentTarget.setPointerCapture(e.pointerId); } catch (_) {}
    window.addEventListener('pointermove', knobPointerMove);
    window.addEventListener('pointerup', knobPointerUp);
    window.addEventListener('pointercancel', knobPointerUp);
  }

  function knobPointerMove(e) {
    if (!knobDrag) return;
    if (!knobDrag.active) {
      // Pas een sleep na >8px beweging — daaronder blijft het een gewone klik.
      if (Math.hypot(e.clientX - knobDrag.startX, e.clientY - knobDrag.startY) < KNOB_DRAG_THRESHOLD_PX) return;
      knobDrag.active = true;
      if (knobDrag.mode === 'paint') {
        // De click op de eerste knop wordt straks onderdrukt (knobDragJustEnded);
        // die eerste knop hier zelf in de doelstand zetten.
        veegKnop(knobDrag.div, knobDrag.fromIdx);
      }
    }
    // Doelpositie via hit-test onder de cursor — werkt in horizontale én verticale layout.
    const el = document.elementFromPoint(e.clientX, e.clientY);
    const hit = el && el.closest ? el.closest('[data-knob-div]') : null;
    if (knobDrag.mode === 'paint') {
      // Schilderen mag over divisiegrenzen heen: elke knop onder de cursor
      // krijgt de doelstand, één keer per sleep. Registers en koppels door elkaar mag ook.
      if (hit) veegKnop(hit.dataset.knobDiv, parseInt(hit.dataset.knobIdx, 10));
      return;
    }
    if (hit && hit.dataset.knobDiv === knobDrag.div) {
      knobDrag.overIdx = parseInt(hit.dataset.knobIdx, 10);
    } else {
      knobDrag.overIdx = null; // buiten de eigen divisie → geen geldig doel
    }
    knobDrag = knobDrag; // reactieve update voor de visuele feedback
  }

  function isKoppelGroep(groep) { return isKoppelSleutel(groep) || groep.startsWith(bordSleutel('coupler', '')); }
  function knopStaatAan(groep, knop) { return !!(isKoppelGroep(groep) || knop.tremulantVan ? knop.active : knop.drawn); }

  // Zet een register of koppel in de gevraagde stand (één keer per sleep). De
  // stand wordt uit de huidige orgeldata gelezen; de opdracht draait hem om.
  function veegKnop(groep, idx) {
    const knop = knoppenVan(groep)[idx];
    if (!knobDrag || !knop || knobDrag.painted.has(knop.id)) return;
    knobDrag.painted.add(knop.id);
    if (knopStaatAan(groep, knop) === knobDrag.target) return;
    if (knop.tremulantVan) setTremActive(knop.tremulantVan, knobDrag.target);
    else if (knop.__toy) zetToy(knop.__toy_name, knobDrag.target);
    else dispatch(isKoppelGroep(groep) ? 'toggleCoupler' : 'toggleStop', knop.id);
  }

  function knobPointerUp(e) {
    window.removeEventListener('pointermove', knobPointerMove);
    window.removeEventListener('pointerup', knobPointerUp);
    window.removeEventListener('pointercancel', knobPointerUp);
    const d = knobDrag;
    knobDrag = null;
    if (!d || !d.active) return; // geen sleep geweest → het click-event togglet gewoon
    // De click die op deze pointerup volgt mag het register NIET togglen.
    knobDragJustEnded = true;
    setTimeout(() => { knobDragJustEnded = false; }, 0);
    if (e.type === 'pointercancel') return;
    if (d.mode !== 'reorder') return; // schilderen is al tijdens het slepen gebeurd
    if (d.overIdx === null || Number.isNaN(d.overIdx) || d.overIdx === d.fromIdx) return;
    reorderStop(d.div, d.fromIdx, d.overIdx);
  }

  $: if (organInfo) { loadStopOrder(); loadStopGroupOverride(); }

  // Apply stop order to displayOrgan.
  // `stopOrder` is passed as an argument so Svelte tracks it as a dependency
  // (sortStops reads it internally; Svelte only tracks directly-referenced vars).
  // regel: wat er onder de naam staat (voetmaat, of bij een mengwerk het
  // aantal koren in de schrijfwijze van de gekozen taal, 0.7.66). Hier één keer
  // uitgerekend, zodat de knoppen, de crescendotabel, de sorteerlijst en het
  // intonatiepaneel allemaal hetzelfde tonen en meewisselen met de taal.
  function buildDisplayOrgan(organ, _order, fmt, toysAanArg) {
    const base = organ || demoOrgan;
    if (!base) return base;
    const divs = base.divisions.map(d => ({
      ...d,
      // regelKort: in de platte stand (naam en regel naast elkaar) bij een
      // mengwerk alleen het aantal; "1-8 st. 8'" drukte de naam daar weg.
      stops: sortStops(d.stops, d.name).map(s => ({
        ...s,
        regel: registerRegel(s, fmt),
        regelKort: s.mengwerk && s.koren ? korenTekst(s.koren, fmt) : registerRegel(s, fmt),
      })),
    }));
    // Speelgoed als eigen virtuele divisie (0.8.75): elke toy een knop
    // met een eigen id ("__toy__NAAM"); de klik-handler herkent dat en
    // schakelt via set_toy_active i.p.v. toggle_stop. Zo kan de divisie
    // net als elke andere getoond of verborgen worden, en vervalt de
    // werkbalk-strook met losse speelgoedknoppen.
    const toys = (base.background_sounds || []).filter(b => b.kind === 'toy');
    if (toys.length > 0) {
      divs.push({
        name: '__toys__',
        display_name: $t('toolbar.toys'),
        has_swell: false,
        has_tremulant: false,
        is_pedal: false,
        __toy_division: true,
        stops: toys.map((toy, i) => ({
          id: '__toy__' + toy.name,
          // Geen registerklik-sample voor effectregisters; 0 zorgt dat
          // play_stop_click_now in de UI wordt overgeslagen (vereist > 0).
          internal_stop_id: 0,
          name: toy.name,
          pitch: '',
          regel: '',
          regelKort: '',
          drawn: !!(toysAanArg && toysAanArg[toy.name]),
          groep: 'overig',
          familie: 'effect',
          first_midi_note: 0,
          last_midi_note: 0,
          mengwerk: false,
          midi_action_code: 0,
          has_tremulant: false,
          is_reed: false,
          __toy: true,
          __toy_name: toy.name,
        })),
        tremulant_kind: null,
      });
    }
    return { ...base, divisions: divs };
  }
  $: rangsFmt = $t('stops.ranks_format');
  $: displayOrgan = buildDisplayOrgan(organInfo, stopOrder, rangsFmt, toysAan);
  // " 4 st." / " 8'" achter een naam in een lijst, of niets.
  function metRegel(s) {
    const r = registerRegel(s, rangsFmt);
    return r ? ' ' + r : '';
  }

  // Reset selectedDivisions whenever the organ (divisions) changes
  let prevDivisionNames = '';
  $: {
    const names = displayOrgan?.divisions?.map(d => d.name).join(',') || '';
    if (names && names !== prevDivisionNames) {
      prevDivisionNames = names;
      selectedDivisions = displayOrgan.divisions.map(d => d.name);
      if (!secondary && organInfo?.id) {
        // Eigen volgorde/keuze van het HOOFDvenster bij dít orgel terugzetten.
        const bewaard = leesDivisieVolgorde();
        if (bewaard.length) selectedDivisions = pasDivisieVolgordeToe(bewaard);
      }
      if (secondary && organInfo?.id) {
        // Divisiekeuze + layout van dít scherm bij dít orgel terugzetten
        // (per-scherm-state; zie lib/panelState.js). De knopmaat van dit
        // scherm NIET hier lezen maar in loadUiPrefsForOrgan: knopHoogteStijl
        // en bandRijen draaien eerder in dezelfde ronde en zouden de oude
        // hoogte houden (ovale knoppen, 0.7.62).
        const st = loadPanelState(organInfo.id, panelNumber);
        if (st && Array.isArray(st.divisions) && st.divisions.length > 0) {
          const valid = st.divisions.filter(n => displayOrgan.divisions.some(d => d.name === n));
          if (valid.length > 0) selectedDivisions = valid;
        }
        if (st?.layout === 'horizontal' || st?.layout === 'vertical') {
          mainLayout = st.layout;
        } else {
          // Migratie: layout-key van het oude RegisterPanel (per orgel gedeeld).
          const legacy = readOrganUiPref('jm-orgue-panel-layout');
          if (legacy === 'horizontal' || legacy === 'vertical') mainLayout = legacy;
        }
      }
    }
  }

  // Een herlaad met hetzelfde id krijgt ook een nieuwe generatie. App wacht op
  // deze herstelactie voordat de migratiebewaking automatisch opslaan vrijgeeft.
  let crescLoadedFor = '';
  let organSettingsPromise = Promise.resolve();
  export function wachtOpOrgelinstellingen() { return organSettingsPromise; }
  $: if (organInfo && organInfo.id && `${organInfo.id}::${audioEpoch}::${organLoadEpoch}` !== crescLoadedFor) {
    crescLoadedFor = `${organInfo.id}::${audioEpoch}::${organLoadEpoch}`;
    const sleutel = crescLoadedFor;
    const isCurrent = () => `${organInfo?.id}::${audioEpoch}::${organLoadEpoch}` === sleutel;
    const doeHerstel = bewaakOrgelHerstel(isCurrent);
    tremActive = {};
    remoteLayoutReady = false;
    organSettingsPromise = (async () => {
      await doeHerstel(() => loadCrescendoForOrgan(isCurrent));
      await doeHerstel(() => loadAudioSettingsForOrgan(!secondary));
      // Na de huidige Svelte-ronde laden, zodat ook afgeleide knopmaten en
      // stijlen opnieuw worden berekend.
      await doeHerstel(tick);
      loadUiPrefsForOrgan();
    })();
    // Ook bij een niet door App gestarte refresh (secundair venster/audio-
    // herbouw) blijft een mislukking afgehandeld. App kan dezelfde afwijzing
    // nog steeds opvangen via wachtOpOrgelinstellingen().
    organSettingsPromise.catch(e => console.error('Orgelinstellingen herstellen mislukt:', e));
  }

  // Bibliotheek laden zodra het startscherm getoond wordt. Alleen in het
  // hoofdvenster: een extra registerscherm toont de bibliotheek hooguit een
  // oogwenk (tot organInfo binnen is) en zou anders per venster alle
  // kaartafbeeldingen opnieuw ophalen.
  $: if (showOrganBrowser && !secondary) { loadLibrary(); }

  function toggleDivision(name) {
    if (selectedDivisions.includes(name)) {
      if (selectedDivisions.length > 1) {
        selectedDivisions = selectedDivisions.filter(d => d !== name);
      }
    } else {
      selectedDivisions = [...selectedDivisions, name];
    }
    bewaarDivisieKeuze();
  }

  // ===== Volgorde en keuze van de werken (0.7.58) =====
  // Hetzelfde model als de registervolgorde binnen een divisie (stopOrder):
  // per orgel in localStorage, bij het laden gefilterd op wat dit orgel echt
  // heeft, en onbekende werken achteraan. selectedDivisions ís de
  // schermvolgorde (zie de {#each} in de divisions-container), dus die array
  // bewaren we rechtstreeks — hij bevat zowel de volgorde als de keuze.
  //
  // Let op: displayOrgan.divisions blijft ONGEMOEID in orgelvolgorde. Daar
  // hangen indexen aan (tremulant-actiecodes, windgroepen, zwelkoppelingen,
  // uitgangskanalen); alleen de presentatie verschuift.
  function leesDivisieVolgorde() {
    try {
      const raw = readOrganUiPref('jm-orgue-division-order');
      const lijst = raw ? JSON.parse(raw) : null;
      return Array.isArray(lijst) ? lijst.filter(n => typeof n === 'string') : [];
    } catch (e) { return []; }
  }

  function pasDivisieVolgordeToe(bewaard) {
    const bestaat = displayOrgan.divisions.map(d => d.name);
    const geldig = bewaard.filter(n => bestaat.includes(n));
    if (!geldig.length) return bestaat;
    // Werken die na een herimport zijn bijgekomen horen achteraan, niet weg.
    return [...geldig, ...bestaat.filter(n => !geldig.includes(n))];
  }

  function bewaarDivisieKeuze() {
    if (secondary) {
      // Per scherm onthouden (lib/panelState.js).
      savePanelState(organInfo?.id, panelNumber, { divisions: selectedDivisions });
    } else if (organInfo?.id) {
      localStorage.setItem(organUiKey('jm-orgue-division-order'), JSON.stringify(selectedDivisions));
      publishRemoteLayout();
    }
  }

  function herstelDivisieVolgorde() {
    if (secondary || !organInfo?.id) return;
    localStorage.removeItem(organUiKey('jm-orgue-division-order'));
    selectedDivisions = displayOrgan.divisions.map(d => d.name);
    publishRemoteLayout();
  }

  // Staat er een eigen volgorde/keuze? Dan pas tonen we de herstelknop.
  $: eigenDivisieVolgorde = !secondary && !!displayOrgan
    && selectedDivisions.join(',') !== displayOrgan.divisions.map(d => d.name).join(',');

  // De knoppenrij toont wat je ziet: eerst de zichtbare werken in
  // schermvolgorde, daarna de uitgezette.
  $: divisieKnoppen = displayOrgan
    ? [...selectedDivisions.filter(n => displayOrgan.divisions.some(d => d.name === n)),
       ...displayOrgan.divisions.map(d => d.name).filter(n => !selectedDivisions.includes(n))]
    : [];

  // Slepen om de werken van volgorde te wisselen. Zelfde pointer-aanpak als de
  // registerknoppen: native drag-and-drop toont in WebView2 een verbodsteken.
  let divDrag = null; // { fromIdx, startX, startY, active, overIdx }
  let divDragJustEnded = false;

  function divPointerDown(e, idx) {
    if (simpleMode) return;
    if (e.pointerType === 'mouse' && e.button !== 0) return;
    divDrag = { fromIdx: idx, startX: e.clientX, startY: e.clientY, active: false, overIdx: idx };
    window.addEventListener('pointermove', divPointerMove);
    window.addEventListener('pointerup', divPointerUp);
    window.addEventListener('pointercancel', divPointerUp);
  }

  function divPointerMove(e) {
    if (!divDrag) return;
    if (!divDrag.active) {
      if (Math.abs(e.clientX - divDrag.startX) < KNOB_DRAG_THRESHOLD_PX
        && Math.abs(e.clientY - divDrag.startY) < KNOB_DRAG_THRESHOLD_PX) return;
      divDrag.active = true;
    }
    const el = document.elementFromPoint(e.clientX, e.clientY);
    const doel = el && el.closest('[data-div-idx]');
    if (doel) {
      const idx = parseInt(doel.getAttribute('data-div-idx'), 10);
      if (!isNaN(idx)) divDrag.overIdx = idx;
    }
    divDrag = divDrag;
  }

  function divPointerUp(e) {
    window.removeEventListener('pointermove', divPointerMove);
    window.removeEventListener('pointerup', divPointerUp);
    window.removeEventListener('pointercancel', divPointerUp);
    const d = divDrag;
    divDrag = null;
    if (!d || !d.active || e.type === 'pointercancel') return;
    // Na een sleep mag de klik eronder het werk niet ook nog uitzetten.
    divDragJustEnded = true;
    setTimeout(() => { divDragJustEnded = false; }, 0);
    if (d.overIdx === d.fromIdx) return;
    verplaatsDivisie(d.fromIdx, d.overIdx);
  }

  // Herschikken gebeurt op de GETOONDE lijst (divisieKnoppen), zodat de
  // indexen altijd kloppen met wat de gebruiker ziet. Uitgezette werken staan
  // daar achteraan; een werk dat je daar naartoe sleept blijft gewoon uit.
  function verplaatsDivisie(fromIdx, toIdx) {
    const lijst = [...divisieKnoppen];
    if (fromIdx < 0 || fromIdx >= lijst.length || toIdx < 0 || toIdx >= lijst.length) return;
    const [naam] = lijst.splice(fromIdx, 1);
    lijst.splice(toIdx, 0, naam);
    selectedDivisions = lijst.filter(n => selectedDivisions.includes(n));
    bewaarDivisieKeuze();
  }
</script>

<svelte:window bind:innerWidth={vensterBreedte} on:click={() => { indelingOpen = false; midiMenuOpen = false; }} />

<main class="console">
  {#if simpleMode && !secondary && activeView === 'basisinstellingen' && !showOrganBrowser}
    {#key wizardOrganId}
      <BasicSettings {organInfo} {audioDevices} {selectedAudioDevice} {audioRunning}
        testChannel={(Number(outputPairSel) || 0) * 2} applyAudioOutput={applyBasicAudioOutput}
        {audioChannels} activeProfile={audioProfiles?.active} headphoneDevice={audioProfiles?.headphones?.device || ''} {divisionOutputChannels}
        routesReady={routingContext === routingReadyFor && !loading} routeReadError={routingReadError} {routingNeedsReload}
        outputSwitching={audioProfileSwitching || routingWritePending} {saveDivisionOutputs} on:refreshRoutes={refreshDivisionChannelMirror}
        on:reloadOrgan={reloadCurrentOrgan}
        {midiDevices} {selectedMidiDevice} {midiConnected} {midiMapByDiv}
        {swellBindings} {learningSwellDivision} learnSwell={learnSwellPedal} closeSwell={closeBasicSwell} finish={finishBasicSetup}
        on:selectAudioDevice on:setHeadphones on:connectMidi on:setMidiMapping />
    {/key}
  {:else if loading}
    <div class="loading-container fade-in">
      <div class="spinner"></div>
      <div class="loading-text">{loadingMessage}</div>
      <div class="loading-progress">
        <div class="loading-progress-bar" style="width: {loadingProgress}%"></div>
      </div>
      <button class="btn btn-ghost btn-sm" on:click={() => dispatch('cancelLoad')}
              style="margin-top: 1.2rem;" title={$t('actions.cancel_load_title')}>
        {$t('actions.cancel_load')}
      </button>
    </div>

  {:else if showOrganBrowser}
    <div class="organ-browser slide-up">
      <div class="organ-browser-header">
        <div class="organ-browser-titlegroup">
          <h1 class="organ-browser-title">{$t('library.title')}</h1>
          <!-- Taal meteen op het startscherm: dezelfde store en dezelfde
               setLocale als de taalkaarten in Algemene Instellingen, dus beide
               plekken lopen vanzelf in de pas (bewaard in localStorage). -->
          <div class="lang-switch" role="group" aria-label={$t('settings.language')}>
            {#each AVAILABLE_LOCALES as code}
              <button
                type="button"
                class="btn btn-secondary btn-sm"
                class:active={$locale === code}
                aria-pressed={$locale === code}
                title={LOCALE_LABELS[code]}
                on:click={() => setLocale(code)}
              >{code.toUpperCase()}</button>
            {/each}
            <button type="button" class="btn btn-ghost btn-sm lang-missing" title={$t('library.language_missing_title')}
              on:click={openLanguageRequest}>{$t('library.language_missing')}</button>
          </div>
        </div>
        <div class="organ-browser-actions">
          <button class="btn btn-secondary btn-sm" on:click={openOrganFile} title={$t('library.open_organ_file')}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/>
              <line x1="12" y1="11" x2="12" y2="17"/>
              <line x1="9" y1="14" x2="15" y2="14"/>
            </svg>
            {$t('library.open_organ_file')}
          </button>
          <button class="btn btn-secondary btn-sm" on:click={scanSampleFolder} title={$t('library.scan_folder')}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M3 7v10a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-6l-2-2H5a2 2 0 0 0-2 2z"/>
              <circle cx="12" cy="13" r="3"/>
            </svg>
            {$t('library.scan_folder')}
          </button>
          {#if !simpleMode}
          <button class="btn btn-secondary btn-sm" on:click={exportOrganFile} title={$t('library.export')}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
              <polyline points="7 10 12 15 17 10"/>
              <line x1="12" y1="15" x2="12" y2="3"/>
            </svg>
            {$t('library.export')}
          </button>
          <button class="btn btn-secondary btn-sm" on:click={() => { showOrganBrowser = false; dispatch('setView', 'algemene-instellingen'); }} title={$t('library.app_settings_button')}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <circle cx="12" cy="12" r="3"/>
              <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"/>
            </svg>
            {$t('library.app_settings_button')}
          </button>
          {/if}
        </div>
      </div>

      <div class="organ-library-wrap">
        <!-- Touch-vriendelijke pijlknoppen voor het bibliotheekraster. Alleen
             zichtbaar als er meer kaarten zijn dan er in het venster passen,
             want anders staan ze alleen in de weg. Klik scrolt ongeveer 80 %
             van de zichtbare hoogte. -->
        {#if libraryOverflow}
          <button class="library-scroll-btn library-scroll-up" on:click={() => scrollLibrary(-1)}
                  disabled={libraryAtTop}
                  title={$t('library.scroll_up_title')}
                  aria-label={$t('library.scroll_up_title')}>▲</button>
          <button class="library-scroll-btn library-scroll-down" on:click={() => scrollLibrary(1)}
                  disabled={libraryAtBottom}
                  title={$t('library.scroll_down_title')}
                  aria-label={$t('library.scroll_down_title')}>▼</button>
        {/if}
      <div class="organ-library-grid" bind:this={libraryGridEl} on:scroll={updateLibraryScrollState}>
        {#each libraryOrgans as organ}
          <div
            class="library-card"
            on:click={() => { if (!clickFiredByRefresh(organ)) loadLibraryOrgan(organ); }}
            on:keypress={(e) => e.key === 'Enter' && e.target === e.currentTarget && loadLibraryOrgan(organ)}
            on:pointerdown={(e) => startRefreshImage(e, organ)}
            on:pointerup={() => cancelRefreshImage(organ)}
            on:pointerleave={() => cancelRefreshImage(organ)}
            on:pointercancel={() => cancelRefreshImage(organ)}
            title={simpleMode ? organ.name : $t('library.refresh_hold_hint')}
            role="button"
            tabindex="0"
          >
            <div class="library-card-actions">
              {#if !simpleMode}
              {#if organ.image_manual}
                <button
                  class="library-card-btn"
                  on:click={(e) => autoOrganImage(e, organ)}
                  title={$t('library.image_auto')}
                  aria-label={$t('library.image_auto')}
                >
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2">
                    <polyline points="1 4 1 10 7 10"/>
                    <path d="M3.51 15a9 9 0 1 0 2.13-9.36L1 10"/>
                  </svg>
                </button>
              {/if}
                <button
                  class="library-card-btn"
                  on:click={(e) => onlineZoeken(e, organ)}
                  title={$t('library.online_search')}
                  aria-label={$t('library.online_search')}
                >
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <circle cx="12" cy="12" r="10"/>
                    <path d="M2 12h20M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>
                  </svg>
                </button>
              <button
                class="library-card-btn"
                on:click={(e) => chooseOrganImage(e, organ)}
                title={$t('library.choose_image')}
                aria-label={$t('library.choose_image')}
              >
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/>
                  <circle cx="12" cy="13" r="4"/>
                </svg>
              </button>
              {/if}
              <button
                class="library-card-delete library-card-btn"
                on:click={(e) => removeFromLibrary(e, organ.id)}
                title={$t('library.remove_from_library')}
              >&times;</button>
            </div>
            <div class="library-card-image">
              {#if organImages[organ.id]}
                <img src={organImages[organ.id]} alt={organ.name} />
              {:else}
                <svg width="48" height="48" viewBox="0 0 36 36" fill="none">
                  <rect x="4" y="6" width="5" height="26" rx="1.5" fill="currentColor" opacity="0.3"/>
                  <rect x="11" y="10" width="5" height="22" rx="1.5" fill="currentColor" opacity="0.4"/>
                  <rect x="18" y="4" width="5" height="28" rx="1.5" fill="currentColor" opacity="0.5"/>
                  <rect x="25" y="8" width="5" height="24" rx="1.5" fill="currentColor" opacity="0.4"/>
                </svg>
                <!-- Geen foto gevonden: hier zelf een foto kiezen. -->
                {#if !simpleMode}<button class="library-card-pick" on:click={(e) => chooseOrganImage(e, organ)}>
                  {$t('library.choose_image')}
                </button>{/if}
              {/if}
            </div>
            <div class="library-card-info">
              <div class="library-card-name">{organ.name}</div>
              <!-- "bouwer · plaats" onder de naam. Een gescande sample-map zonder
                   JM-Rec-manifest heeft geen echte bouwer/plaats (bouwer =
                   "Custom Samples", plaats = het mappad) — dan niets tonen. -->
              {#if cardSub(organ)}
                <div class="library-card-sub">{cardSub(organ)}</div>
              {/if}
              <div class="library-card-meta">{$t('library.stops_count').replace('{count}', organ.stop_count)}</div>
              {#if letOpPerOrgel[organSleutel(organ)]}
                <div class="library-card-warn">{letOpPerOrgel[organSleutel(organ)]}</div>
              {/if}
              {#if organ.image_credit}
                <div class="library-card-credit">
                  <a href={organ.image_credit.source_url} target="_blank" rel="noopener"
                     on:click|stopPropagation>
                    {organ.image_credit.source_name}
                  </a>{#if organ.image_credit.author}
                    · {organ.image_credit.author}
                  {/if}{#if organ.image_credit.license}
                    · {organ.image_credit.license}
                  {/if}
                </div>
              {/if}
            </div>
          </div>
        {/each}

        <!-- Geïnstalleerde sets met een nieuwere versie in het manifest: als "update" bovenaan het
             aanbod. Zelfde downloadroute; na afloop is de nieuwe versie onthouden en verdwijnt de tegel. -->
        {#each updateSets as s (s.id)}
          <div
            class="library-card library-card-online library-card-update"
            class:library-card-busy={onlineBusy === s.id}
            title={$t('library.update_title')}
            on:click={() => werkSetBij(s)}
            on:keypress={(e) => e.key === 'Enter' && e.target === e.currentTarget && werkSetBij(s)}
            role="button"
            tabindex="0"
          >
            <div class="library-card-image">
              <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" opacity="0.7">
                <path d="M21 12a9 9 0 1 1-2.64-6.36"/>
                <polyline points="21 3 21 9 15 9"/>
              </svg>
            </div>
            <div class="library-card-info">
              <div class="library-card-name">{s.naam}</div>
              <div class="library-card-meta">
                {#if onlineBusy === s.id}
                  {onlineFase === 'uitpakken' ? $t('library.unpacking') : $t('library.downloading')} {onlinePct}%
                  <button class="library-card-cancel" on:click|stopPropagation={() => annuleerDownload(s)}>{$t('library.download_cancel')}</button>
                {:else}
                  <span class="library-card-badge">{$t('library.update_available')}</span>
                  {$t('library.download_size').replace('{mb}', s.zip_mb || '?')}
                {/if}
              </div>
              {#if s.beschrijving}
                <div class="library-card-meta">{manifestTekst(s, 'beschrijving', $locale)}</div>
              {/if}
            </div>
          </div>
        {/each}

        <!-- Sets die nog te downloaden zijn: tegels in hetzelfde raster als de orgels
             (stippelrand en downloadpijl); ze verdwijnen zodra ze geïnstalleerd zijn. -->
        {#each onlineSets as s (s.id)}
          <div
            class="library-card library-card-online"
            class:library-card-busy={onlineBusy === s.id}
            title={$t('library.online_title')}
            on:click={() => downloadOnlineSet(s)}
            on:keypress={(e) => e.key === 'Enter' && e.target === e.currentTarget && downloadOnlineSet(s)}
            role="button"
            tabindex="0"
          >
            <div class="library-card-image">
              <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" opacity="0.55">
                <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
                <polyline points="7 10 12 15 17 10"/>
                <line x1="12" y1="15" x2="12" y2="3"/>
              </svg>
            </div>
            <div class="library-card-info">
              <div class="library-card-name">{s.naam}</div>
              <div class="library-card-meta">
                {#if onlineBusy === s.id}
                  {onlineFase === 'uitpakken' ? $t('library.unpacking') : $t('library.downloading')} {onlinePct}%
                  <button class="library-card-cancel" on:click|stopPropagation={() => annuleerDownload(s)}>{$t('library.download_cancel')}</button>
                {:else}
                  {$t('library.download_size').replace('{mb}', s.zip_mb || '?')}
                {/if}
              </div>
              {#if s.beschrijving}
                <div class="library-card-meta">{manifestTekst(s, 'beschrijving', $locale)}</div>
              {/if}
              {#if s.let_op}
                <div class="library-card-warn">{manifestTekst(s, 'let_op', $locale)}</div>
              {/if}
            </div>
          </div>
        {/each}

        {#if libraryOrgans.length === 0}
          <div class="library-empty">
            <svg width="48" height="48" viewBox="0 0 36 36" fill="none">
              <rect x="4" y="6" width="5" height="26" rx="1.5" fill="currentColor" opacity="0.15"/>
              <rect x="11" y="10" width="5" height="22" rx="1.5" fill="currentColor" opacity="0.2"/>
              <rect x="18" y="4" width="5" height="28" rx="1.5" fill="currentColor" opacity="0.25"/>
              <rect x="25" y="8" width="5" height="24" rx="1.5" fill="currentColor" opacity="0.2"/>
            </svg>
            <p>{$t('library.empty_title')}</p>
            <p>{$t('library.empty_hint')}</p>
          </div>
        {/if}
      </div>
      </div><!-- /.organ-library-wrap -->

      <!-- Waar je meer samplesets vindt. Bewust twee vaste adressen: beide
           bieden vrij te gebruiken sets die JM-Orgue rechtstreeks inleest. -->
      <h2 class="organ-browser-subtitle">{$t('library.elders_title')}</h2>
      <p class="organ-browser-hint">{$t('library.elders_hint')}</p>
      <div class="library-links">
        {#each SAMPLESET_BRONNEN as bron}
          <button class="library-link" on:click={() => openExterneLink(bron.url)}>
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>
              <polyline points="15 3 21 3 21 9"/>
              <line x1="10" y1="14" x2="21" y2="3"/>
            </svg>
            <span class="library-link-naam">{bron.naam}</span>
            <span class="library-link-url">{bron.toon}</span>
          </button>
        {/each}
        <button class="library-link library-link-handleiding" on:click={() => openExterneLink(handleidingUrl($locale))} title={$t('library.manual_title')}>
          <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/>
            <path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>
          </svg>
          <span class="library-link-naam">{$t('library.manual')}</span>
          <span class="library-link-url">PDF</span>
        </button>
      </div>
    </div>

    <!-- Online zoek-modal (0.8.74): toont top-3 Wikimedia-treffers; klik om te
         kiezen. Attributie wordt mee opgeslagen. -->
    {#if onlineZoekModal}
      <div class="online-image-modal" on:click|self={sluitOnlineModal} role="dialog" aria-modal="true">
        <div class="online-image-inhoud">
          <div class="online-image-kop">
            <h3>{$t('library.online_search')}: {onlineZoekModal.organ.name}</h3>
            <button class="online-image-sluit" on:click={sluitOnlineModal} aria-label={$t('common.close')}>&times;</button>
          </div>
          <form class="online-image-velden" on:submit|preventDefault={onlineZoekenMetVelden}>
            <label><span>{$t('library.online_field_church')}</span><input type="text" bind:value={onlineVelden.kerk} disabled={onlineZoekModal.busy} /></label>
            <label><span>{$t('library.online_field_place')}</span><input type="text" bind:value={onlineVelden.plaats} disabled={onlineZoekModal.busy} /></label>
            <label><span>{$t('library.online_field_builder')}</span><input type="text" bind:value={onlineVelden.bouwer} disabled={onlineZoekModal.busy} /></label>
            <button type="submit" class="btn btn-secondary btn-sm" disabled={onlineZoekModal.busy}>{$t('library.online_query_search')}</button>
          </form>
          <form class="online-image-zoekbalk" on:submit|preventDefault={onlineZoekenMetTerm}>
            <input type="text" bind:value={onlineZoekTerm} placeholder={$t('library.online_query_placeholder')} disabled={onlineZoekModal.busy} />
            <button type="submit" class="btn btn-secondary btn-sm" disabled={onlineZoekModal.busy || !onlineZoekTerm.trim()}>{$t('library.online_query_search')}</button>
          </form>
          {#if onlineZoekModal.busy}
            <div class="online-image-bezig">{$t('library.online_busy')}</div>
          {:else if onlineZoekModal.error}
            <div class="online-image-fout">{onlineZoekModal.error}</div>
          {:else}
            <div class="online-image-grid">
              {#each onlineZoekModal.hits as hit, i (hit.full_url)}
                <button class="online-image-hit" on:click={() => kiesOnlineHit(hit)}>
                  <img src={hit.thumb_url} alt={hit.caption || hit.title} loading="lazy" />
                  <div class="online-image-meta">
                    <div class="online-image-src">{hit.source_name}</div>
                    {#if hit.author}
                      <div class="online-image-auteur">{hit.author}</div>
                    {/if}
                    {#if hit.license}
                      <div class="online-image-licentie">{hit.license}</div>
                    {/if}
                  </div>
                </button>
              {/each}
            </div>
          {/if}
          <p class="online-image-voet">{$t('library.online_notice')}</p>
        </div>
      </div>
    {/if}

  {:else if activeView === 'orgelbouwer' && !simpleMode && !secondary}
    <OrganBuilder bind:this={organBuilder} {organInfo}
      on:dirty={(e) => organDraftDirty = e.detail}
      on:saving={(e) => organProjectSaving = e.detail}
      on:load={(e) => dispatch('loadOrgan', e.detail.path)}
      on:console={() => dispatch('setView', 'consolebouwer')} />

  {:else if displayOrgan}

    <!-- ========== ORGEL VIEW ========== -->
    {#if activeView === 'orgel'}
      <div class="orgel-view" class:speeltafel-modus={speeltafelModus}>
        {#if fitMelding}
          <!-- Zwevend, zodat het tonen van de melding de indeling niet verandert. -->
          <div class="fit-melding">{fitMelding}</div>
        {/if}
        {#if speeltafelModus}
          <!-- Speeltafelmodus: alleen deze smalle strook boven de registers.
               Zichtbaar en niet op zweven, want op een aanraakscherm bestaat
               zweven niet. De balken die "Balken" terughaalt liggen als laag
               ónder deze strook, zodat hij altijd bereikbaar blijft. -->
          <div class="speeltafel-strook">
            <button
              class="speeltafel-knop"
              class:actief={balkenZichtbaar}
              on:click={() => dispatch('toggleBalken')}
              title={balkenZichtbaar ? $t('speeltafel.hide_bars') : $t('speeltafel.show_bars')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                {#if balkenZichtbaar}
                  <polyline points="18 15 12 9 6 15"/>
                {:else}
                  <polyline points="6 9 12 15 18 9"/>
                {/if}
              </svg>
              {balkenZichtbaar ? $t('speeltafel.hide_bars') : $t('speeltafel.show_bars')}
            </button>
            <!-- Motor-sleutel in volledig scherm (0.8.90): alleen zolang de
                 werkbalk (met de echte sleutel) verborgen is — nooit twee
                 sleutels op één scherm. -->
            {#if !secondary && !balkenZichtbaar}
              <button
                class="speeltafel-knop speeltafel-motor"
                class:actief={motorAan}
                on:click={() => zetMotor(!motorAan)}
                title={motorAan ? $t('toolbar.motor_on') : $t('toolbar.motor_off')}
                aria-pressed={motorAan}
              >
                <span class="speeltafel-motor-lamp" aria-hidden="true"></span>
                {$t('toolbar.motor')} {motorAan ? $t('toolbar.motor_state_on') : $t('toolbar.motor_state_off')}
              </button>
            {/if}
            <button class="speeltafel-knop" on:click={() => dispatch('toggleSpeeltafel')} title={$t('speeltafel.exit_fullscreen')}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7"/>
              </svg>
              {$t('speeltafel.exit_fullscreen')}
            </button>
            {#if !simpleMode}
            <button
              class="speeltafel-knop speeltafel-uit"
              on:click={() => dispatch('shutdownRequest')}
              title={$t('toolbar.shutdown_title')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M18.36 6.64a9 9 0 1 1-12.73 0"/>
                <line x1="12" y1="2" x2="12" y2="12"/>
              </svg>
              {$t('speeltafel.shutdown')}
            </button>
            {/if}
          </div>
        {/if}
        <!-- Toolbar. In de speeltafelmodus weg tot "Balken" wordt gedrukt; dan
             ligt hij als laag over de registers (styles.css). -->
        <div class="panel-toolbar" class:eigen-console={customConsoleActive}
             class:speeltafel-verborgen={speeltafelModus && !balkenZichtbaar}>
          <!-- Werken in schermvolgorde; slepen wisselt ze om, klikken zet ze
               aan of uit. -->
          <div class="panel-config" class:div-dragging={!!(divDrag && divDrag.active)}>
            <!-- Eigen console: geen werkenkeuze en geen Indeling (het ontwerp bepaalt dat); wel kiezen welk scherm je ziet. -->
            {#if customConsoleActive && (savedConsoleLayout?.pages?.length || 0) > 1}
              {#each savedConsoleLayout.pages as scherm (scherm.id)}
                <button class="panel-div-btn scherm-knop" class:selected={scherm.id === consolePageId}
                  aria-pressed={scherm.id === consolePageId}
                  on:click={() => selectConsolePage({ detail: { pageId: scherm.id } })}>{scherm.name}</button>
              {/each}
            {/if}
            {#each divisieKnoppen as naam, divIdx (naam)}
              <button
                class="panel-div-btn"
                class:selected={selectedDivisions.includes(naam)}
                class:dragging={!!(divDrag && divDrag.active && divDrag.fromIdx === divIdx)}
                class:drag-target={!!(divDrag && divDrag.active && divDrag.overIdx === divIdx && divDrag.fromIdx !== divIdx)}
                data-div-idx={divIdx}
                on:pointerdown={(e) => divPointerDown(e, divIdx)}
                on:click={() => { if (divDragJustEnded) return; toggleDivision(naam); }}
              >{displayOrgan?.divisions?.find(d => d.name === naam)?.display_name || naam}</button>
            {/each}
            {#if !simpleMode && eigenDivisieVolgorde}
              <button
                class="panel-div-reset"
                on:click={herstelDivisieVolgorde}
                title={$t('toolbar.div_order_reset_title')}
              >{$t('toolbar.div_order_reset')}</button>
            {/if}
          </div>
          <div class="panel-toolbar-right">
            <!-- Luisterpositie-schuif (0.7.95): verborgen bij één opnamepositie
                 (dan valt er niets te mengen). Van "bij het orgel" (links) naar
                 "achter in de kerk" (rechts); equal-power crossfade in de
                 backend. De namen onder de schuif zijn de merkstreepjes. -->
            {#if luisterAs.length >= 2}
              <div class="luister-positie" title={$t('toolbar.listen_title')}>
                <span class="luister-label">{$t('toolbar.listen_near')}</span>
                <input
                  type="range" min="0" max="1" step="0.01"
                  value={luisterPos}
                  on:input={(e) => zetLuisterPos(e.currentTarget.value)}
                  aria-label={$t('toolbar.listen_title')}
                />
                <span class="luister-label">{$t('toolbar.listen_far')}</span>
                {#if !simpleMode}<button
                  class="btn btn-ghost btn-sm"
                  class:learning={miscLerenDoel === 'listening_position'}
                  style="padding: 0.1rem 0.4rem; font-size: 0.7rem;"
                  on:click={() => leerMiscCc('listening_position')}
                  title={miscBindingTekst('listening_position', miscCcBindings) || $t('toolbar.midi_learn')}
                >{miscLerenDoel === 'listening_position' ? '…' : (miscBindingTekst('listening_position', miscCcBindings) ? '●' : '↻')}</button>{/if}
              </div>
            {/if}
            <!-- Perspectief-knoppen (0.8.83): heeft de set meerdere
                 opnameperspectieven, dan verschijnen hier compacte knoppen
                 ("front", "rear", "dry", …). Een klik schakelt dat perspectief
                 in of uit — zelfde effect als de vinkjes in Algemene
                 instellingen → Perspectieven. Hoofdscherm alleen; voor
                 Rotterdam en soortgelijke surround-sets scheelt dit een uitstap
                 naar de instellingen tijdens het spelen. -->
            {#if !simpleMode && !secondary && perspectives.length >= 2}
              <div class="persp-strook" title={$t('toolbar.perspective_title')}>
                <span class="persp-strook-label">{$t('toolbar.perspective')}</span>
                {#each perspectives as p (p.name)}
                  <button
                    class="btn btn-ghost btn-sm panel-layout-btn persp-knop"
                    class:aan={p.enabled}
                    on:click={() => setPerspectiveEnabled(p.name, !p.enabled)}
                    title={p.name}
                    aria-pressed={p.enabled}
                  >{p.name}</button>
                {/each}
                <!-- Mini-mixer (0.8.98): aparte knop opent een popover met de
                     volumes per perspectief; voorheen moest je naar
                     Instellingen → Klank. -->
                <button class="btn btn-ghost btn-sm panel-layout-btn persp-mixer-knop"
                        class:aan={perspMixerOpen}
                        on:click={() => perspMixerOpen = !perspMixerOpen}
                        title={$t('perspectives.mixer_title')}
                        aria-expanded={perspMixerOpen}>
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/>
                    <line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/>
                    <line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/>
                    <line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>
                  </svg>
                </button>
                {#if perspMixerOpen}
                  <div class="persp-mixer-popover" role="dialog" aria-label={$t('perspectives.mixer_title')}>
                    <div class="persp-mixer-kop">{$t('perspectives.mixer_title')}</div>
                    {#each perspectives as p (p.name)}
                      {@const pct = Math.max(0, Math.min(200, Math.round(100 * Math.pow(10, (p.gain_db || 0) / 20))))}
                      <label class="persp-mixer-rij">
                        <span class="persp-mixer-naam">{p.name}</span>
                        <input type="range" min="0" max="200" step="1" value={pct}
                               on:input={(e) => setPerspectiveGain(p.name, e.currentTarget.valueAsNumber > 0 ? 20 * Math.log10(e.currentTarget.valueAsNumber / 100) : -60)}
                               on:dblclick={() => setPerspectiveGain(p.name, 0)} />
                        <span class="persp-mixer-pct">{pct}%</span>
                      </label>
                    {/each}
                  </div>
                {/if}
              </div>
            {/if}
            <!-- Motor-knop (0.7.97): schakelt de orgelmotor in of uit met
                 fade-in/uit. Op het hoofdscherm staat de sleutel altijd; op
                 een extra scherm standaard niet (één sleutel per orgel,
                 zoals in het echt), maar via het indelingsmenu altijd aan te
                 zetten (0.9.1) — zonder de sleutel is het geluid niet
                 bedienbaar als het hoofdscherm buiten bereik ligt. Vanaf
                 0.8.81 negeert de audio-engine nieuwe toetsen als de motor
                 uit staat (bestaande noten doven uit via hun eigen
                 release) — dus zonder motor klinkt het orgel niet. -->
            {#if !secondary || showMotorKey}
              <!-- Als sleutelschakelaar (0.8.4): rond schild met een gleuf
                   die van 0 naar I draait, een lampje en de stand in tekst. -->
              <button
                class="btn btn-ghost btn-sm panel-layout-btn motor-sleutel"
                class:motor-aan={motorAan}
                on:click={() => zetMotor(!motorAan)}
                title={motorAan ? $t('toolbar.motor_on') : $t('toolbar.motor_off')}
                aria-label={$t('toolbar.motor_title')}
                aria-pressed={motorAan}
              >
                <span class="sleutel-schild" aria-hidden="true">
                  <span class="sleutel-merk sleutel-merk-0">0</span>
                  <span class="sleutel-merk sleutel-merk-1">I</span>
                  <span class="sleutel-gleuf"></span>
                </span>
                <span class="motor-tekst">
                  <span>{$t('toolbar.motor')}</span>
                  <small>{motorAan ? $t('toolbar.motor_state_on') : $t('toolbar.motor_state_off')}</small>
                </span>
                <span class="motor-lamp" aria-hidden="true"></span>
              </button>
            {/if}
            <!-- Indeling (0.8.90): alle indelingsopties achter één knop —
                 Passend, maten, horizontaal/verticaal, knopvorm, koppel-
                 plaatsing — zodat de dagelijkse bediening (luisterpositie,
                 perspectief, motor) vooraan blijft en er ruimte is voor de
                 registers. Klik buiten het menu of Escape sluit het. -->
            {#if !simpleMode}
            <div class="indeling-wrap" role="group" on:click|stopPropagation on:keydown={(e) => { if (e.key === 'Escape') indelingOpen = false; }}>
              <button
                class="btn btn-ghost btn-sm panel-layout-btn"
                class:aan={indelingOpen}
                on:click={(e) => { indelingLinks = e.currentTarget.getBoundingClientRect().left < 260; indelingOpen = !indelingOpen; }}
                title={$t('toolbar.layout_menu_title')}
                aria-expanded={indelingOpen}
                aria-haspopup="menu"
              >
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                  <line x1="4" y1="7" x2="20" y2="7"/><line x1="4" y1="12" x2="20" y2="12"/><line x1="4" y1="17" x2="20" y2="17"/>
                  <circle cx="9" cy="7" r="2" fill="currentColor"/><circle cx="15" cy="12" r="2" fill="currentColor"/><circle cx="7" cy="17" r="2" fill="currentColor"/>
                </svg>
                {$t('toolbar.layout_menu')}
              </button>
              {#if indelingOpen}
                <div class="indeling-menu" class:links={indelingLinks} role="menu">
            <!-- Speelgoedregisters (0.7.98 → 0.8.75): staan nu altijd als
                 virtuele divisie in de werken-rij. De oude werkbalk-knoppen
                 en de "ster"-schakelaar zijn vervallen. -->
            <button
              class="btn btn-ghost btn-sm panel-layout-btn"
              on:click={passendMaken}
              title={$t('toolbar.fit_title')}
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>
              </svg>
              {$t('toolbar.fit')}
            </button>
            <!-- Breedte en hoogte in één vakje: het zijn twee maten van
                 dezelfde knop, en op een klein scherm is hoogte de schaarse. -->
            <div class="stop-size-control">
              <button class="btn btn-ghost btn-sm stop-size-btn" on:click={() => adjustStopSize(-15)} title={$t('toolbar.size_title')} aria-label={$t('toolbar.size_smaller')}>−</button>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="3" y="6" width="18" height="12" rx="2"/></svg>
              <button class="btn btn-ghost btn-sm stop-size-btn" on:click={() => adjustStopSize(15)} title={$t('toolbar.size_title')} aria-label={$t('toolbar.size_larger')}>+</button>
              <span class="stop-size-scheiding"></span>
              <button class="btn btn-ghost btn-sm stop-size-btn" on:click={() => adjustStopHeight(-STOP_HEIGHT_STAP)} title={$t('toolbar.height_title')} aria-label={$t('toolbar.height_smaller')}>−</button>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="6" y="3" width="12" height="18" rx="2"/></svg>
              <button class="btn btn-ghost btn-sm stop-size-btn" on:click={() => adjustStopHeight(STOP_HEIGHT_STAP)} title={$t('toolbar.height_title')} aria-label={$t('toolbar.height_larger')}>+</button>
            </div>
            <button
              class="btn btn-ghost btn-sm panel-layout-btn"
              on:click={toggleMainLayout}
              title={mainLayout === 'horizontal' ? $t('toolbar.layout_title_vertical') : $t('toolbar.layout_title_horizontal')}
            >
              {#if mainLayout === 'horizontal'}
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <rect x="3" y="3" width="7" height="18" rx="1"/>
                  <rect x="14" y="3" width="7" height="18" rx="1"/>
                </svg>
                {$t('toolbar.vertical')}
              {:else}
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <rect x="3" y="3" width="18" height="7" rx="1"/>
                  <rect x="3" y="14" width="18" height="7" rx="1"/>
                </svg>
                {$t('toolbar.horizontal')}
              {/if}
            </button>
            <button
              class="btn btn-ghost btn-sm panel-layout-btn"
              on:click={toggleKnobShape}
              title={knobShape === 'round' ? $t('toolbar.shape_title_rect') : $t('toolbar.shape_title_round')}
            >
              {#if knobShape === 'round'}
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <rect x="3" y="6" width="18" height="12" rx="2"/>
                </svg>
                {$t('toolbar.rect')}
              {:else}
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <circle cx="12" cy="12" r="9"/>
                </svg>
                {$t('toolbar.round')}
              {/if}
            </button>
            {#if displayOrgan.couplers && displayOrgan.couplers.length > 0}
              <button
                class="btn btn-ghost btn-sm panel-layout-btn"
                on:click={toggleCouplerPlacement}
                title={couplerPlacement === 'bar' ? $t('toolbar.couplers_to_division') : $t('toolbar.couplers_to_bar')}
              >
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/>
                  <path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>
                </svg>
                {$t('toolbar.couplers')}
              </button>
            {/if}
            {#if secondary}
              <!-- Motorsleutel op dit extra scherm tonen (0.9.1). Altijd aan
                   te zetten; standaard uit — een echt orgel heeft één
                   sleutel — maar handig als het paneel het enige scherm is
                   dat binnen handbereik ligt. -->
              <button
                class="btn btn-ghost btn-sm panel-layout-btn"
                class:aan={showMotorKey}
                on:click={() => dispatch('toggleShowMotorKey', !showMotorKey)}
                title={$t('toolbar.show_motor_key_title')}
                aria-pressed={showMotorKey}
              >
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                  <circle cx="8" cy="14" r="4"/>
                  <path d="M12 10l8-8"/>
                  <path d="M17 5l3 3"/>
                </svg>
                {$t('toolbar.show_motor_key')}
              </button>
            {/if}
                </div>
              {/if}
            </div>
            <!-- (0.8.75) Speelgoed-plaatsing-knop vervallen: speelgoed is
                 nu altijd een eigen divisie. -->
            {/if}
            {#if secondary && showPanelHeaderToggle}
              <!-- Hoofdbalk (tabs/profielwissel/start-stop) tonen op dit scherm -->
              <button
                class="btn btn-ghost btn-sm panel-layout-btn"
                on:click={() => dispatch('showHeaderRequest')}
                title={$t('toolbar.bar_title')}
              >
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <polyline points="6 9 12 15 18 9"/>
                </svg>
                {$t('toolbar.bar')}
              </button>
            {/if}
            {#if !simpleMode && !secondary}
              <!-- Hoofdbalk + statusbalk van het hoofdvenster aan/uit: ~90px
                   extra hoogte voor de registers op een klein scherm. -->
              <button
                class="btn btn-ghost btn-sm panel-layout-btn"
                on:click={toggleMainChrome}
                title={$t('toolbar.bar_title')}
              >
                <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  {#if showMainChrome}
                    <polyline points="18 15 12 9 6 15"/>
                  {:else}
                    <polyline points="6 9 12 15 18 9"/>
                  {/if}
                </svg>
                {$t('toolbar.bar')}
              </button>
            {/if}
            <!-- Speeltafelmodus: volledig scherm, alleen registers + setzer.
                 Ook met F11; Escape zet hem weer uit. Sinds 0.7.64 ook op extra
                 schermen, elk scherm apart (PanelApp is daar de eigenaar). -->
            <button
              class="btn btn-ghost btn-sm panel-layout-btn"
              class:active={speeltafelModus}
              on:click={() => dispatch('toggleSpeeltafel')}
              title={$t('toolbar.fullscreen_title')}
            >
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                {#if speeltafelModus}
                  <path d="M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7"/>
                {:else}
                  <path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/>
                {/if}
              </svg>
              {$t('toolbar.fullscreen')}
            </button>
            {#if !simpleMode}
            <button class="btn btn-ghost btn-sm panel-add-btn" on:click={() => openExtraWindow()}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <rect x="2" y="3" width="20" height="14" rx="2"/>
                <line x1="8" y1="21" x2="16" y2="21"/>
                <line x1="12" y1="17" x2="12" y2="21"/>
              </svg>
              {$t('toolbar.new_screen')}
            </button>
            <button
              class="btn btn-ghost btn-sm record-btn"
              class:recording={recorderStatus.recording}
              on:click={toggleRecording}
              title={recorderStatus.recording
                ? $t('toolbar.rec_audio_running').replace('{t}', formatSeconds(recorderStatus.seconds))
                : $t('toolbar.rec_audio_start').replace('{fmt}', opnameFormaat.toUpperCase())}
            >
              <span class="record-dot" class:on={recorderStatus.recording}></span>
              {#if recorderStatus.recording}
                {formatSeconds(recorderStatus.seconds)}
              {:else}
                {opnameFormaat.toUpperCase()}
              {/if}
            </button>
            {#if !recorderStatus.recording}
              <button class="btn btn-ghost btn-sm opname-formaat" on:click={wisselOpnameFormaat}
                title={$t('toolbar.rec_format')} aria-label={$t('toolbar.rec_format')}>⇄</button>
            {/if}
            <!-- MIDI-knop met menu (0.9.56): de knop zelf neemt op zoals altijd; het pijltje ernaast opent een menu
                 om een MIDI-bestand te openen. Is er een bestand (geopend of net opgenomen), dan staat er een
                 afspeelknop naast. Klik buiten het menu of Escape sluit het; die Escape mag niet doorlopen naar de
                 algemene Escape van App.svelte (terug naar de bibliotheek), maar alleen als het menu open is. -->
            {/if}
            <div class="midi-knop-groep" role="group" on:click|stopPropagation on:keydown={(e) => { if (e.key === 'Escape' && midiMenuOpen) { midiMenuOpen = false; e.stopPropagation(); } }}>
              {#if !simpleMode}
              <button
                class="btn btn-ghost btn-sm record-btn midi-record-btn"
                class:recording={midiRec.recording}
                on:click={() => { midiMenuOpen = false; toggleMidiRecording(); }}
                title={midiRec.recording
                  ? $t('toolbar.rec_midi_running').replace('{n}', midiRec.event_count).replace('{t}', formatSeconds(midiRec.seconds))
                  : $t('toolbar.rec_midi_start')}
              >
                <span class="record-dot" class:on={midiRec.recording}></span>
                {#if midiRec.recording}
                  {midiRec.event_count} · {formatSeconds(midiRec.seconds)}
                {:else}
                  MIDI
                {/if}
              </button>
              {/if}
              <button
                class="btn btn-ghost btn-sm"
                class:midi-menu-knop={!simpleMode}
                class:recording={simpleMode && (recorderStatus.recording || midiRec.recording)}
                class:aan={midiMenuOpen}
                on:click={(e) => { midiMenuLinks = e.currentTarget.getBoundingClientRect().left < 260; indelingOpen = false; midiMenuOpen = !midiMenuOpen; }}
                title={simpleMode ? $t('interface_mode.recordings') : $t('toolbar.midi_menu_title')}
                aria-label={simpleMode ? $t('interface_mode.recordings') : $t('toolbar.midi_menu_title')}
                aria-expanded={midiMenuOpen}
                aria-haspopup="menu"
              >
                {#if simpleMode}
                  {#if recorderStatus.recording || midiRec.recording}<span class="record-dot on"></span>{/if}
                  {$t('interface_mode.recordings')}
                  {#if recorderStatus.recording || midiRec.recording}{formatSeconds(Math.max(recorderStatus.recording ? recorderStatus.seconds : 0, midiRec.recording ? midiRec.seconds : 0))}{/if}
                {/if}
                <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">
                  <polyline points="6 9 12 15 18 9"/>
                </svg>
              </button>
              {#if midiMenuOpen}
                <div class="midi-menu" class:links={midiMenuLinks} role="menu">
                  {#if simpleMode}
                    <button class="btn btn-ghost btn-sm" role="menuitem" on:click={() => { midiMenuOpen = false; toggleRecording(); }}>
                      <span class="record-dot" class:on={recorderStatus.recording}></span>
                      MP3 · {recorderStatus.recording ? $t('toolbar.midi_menu_stop_rec') : $t('toolbar.midi_menu_rec')}
                    </button>
                  {/if}
                  <button class="btn btn-ghost btn-sm" role="menuitem" disabled={midiRec.recording} on:click={openMidiBestand}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>
                    </svg>
                    {$t('toolbar.midi_open')}
                  </button>
                  <button class="btn btn-ghost btn-sm" role="menuitem" on:click={() => { midiMenuOpen = false; toggleMidiRecording(); }}>
                    <span class="record-dot" class:on={midiRec.recording}></span>
                    {simpleMode ? 'MIDI · ' : ''}{midiRec.recording ? $t('toolbar.midi_menu_stop_rec') : $t('toolbar.midi_menu_rec')}
                  </button>
                  {#if simpleMode && lastMidiPath && !midiRec.recording}
                    <button class="btn btn-ghost btn-sm" role="menuitem" on:click={() => { midiMenuOpen = false; playLastMidi(); }}>
                      {midiSpeeltNu ? $t('toolbar.midi_stop') : $t('toolbar.midi_play')} · {midiBestandNaam}
                    </button>
                  {/if}
                  {#if !simpleMode && lastMidiPath && midiKanalen.length}
                    <div class="midi-route">
                      <label class="midi-route-aan">
                        <input type="checkbox" checked={midiRouteAan} on:change={(e) => zetMidiRouteAan(e.currentTarget.checked)} />
                        {$t('toolbar.midi_route_toggle')}
                      </label>
                      {#if midiRouteAan}
                        <div class="midi-route-hint">{$t('toolbar.midi_route_hint')}</div>
                        {#each midiRoutes as r (r.channel)}
                          <div class="midi-route-rij">
                            <span class="midi-route-kan">{$t('toolbar.midi_route_channel').replace('{n}', r.channel).replace('{c}', (midiKanalen.find(k => k.channel === r.channel)?.note_count ?? 0))}</span>
                            <select bind:value={r.division} on:change={pasMidiRouteToe}>
                              <option value="">{$t('toolbar.midi_route_none')}</option>
                              {#each midiDivisies as d}<option value={d.naam}>{d.toon}</option>{/each}
                            </select>
                            <select class="midi-route-oct" bind:value={r.octave} on:change={pasMidiRouteToe} title={$t('toolbar.midi_route_octave_title').replace('{n}', r.channel)}>
                              {#each [-2, -1, 0, 1, 2] as o}<option value={o}>{o > 0 ? '+' : ''}{o}</option>{/each}
                            </select>
                          </div>
                        {/each}
                      {/if}
                    </div>
                  {/if}
                </div>
              {/if}
            </div>
            {#if !simpleMode && lastMidiPath && !midiRec.recording}
              <button
                class="btn btn-ghost btn-sm midi-speel-knop"
                class:aan={midiSpeeltNu}
                on:click={playLastMidi}
                title={(midiSpeeltNu ? $t('toolbar.midi_stop_title') : $t('toolbar.midi_play_title')).replace('{naam}', midiBestandNaam)}
              >
                {#if midiSpeeltNu}
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor">
                    <rect x="6" y="6" width="12" height="12" rx="1"/>
                  </svg>
                  {$t('toolbar.midi_stop')}
                {:else}
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor">
                    <polygon points="6,4 20,12 6,20"/>
                  </svg>
                  {$t('toolbar.midi_play')}
                {/if}
              </button>
              {#if midiSpeler.duration_ms > 0 && (midiSpeeltNu || midiSpeler.state === 'paused')}
                <div class="midi-positie" title={$t('toolbar.midi_seek_title')}>
                  <input
                    class="midi-positie-balk"
                    type="range"
                    min="0"
                    max={midiBalkMax}
                    value={midiBalkWaarde}
                    on:input={midiBalkInput}
                    on:change={midiBalkChange}
                    aria-label={$t('toolbar.midi_seek_title')}
                  />
                  <span class="midi-positie-tijd">{formatSeconds(midiBalkWaarde / 1000)} / {formatSeconds(midiSpeler.duration_ms / 1000)}</span>
                </div>
              {/if}
            {/if}
            {#if !simpleMode && !midiRec.recording}
              <button
                class="btn btn-ghost btn-sm"
                on:click={openLiveNotation}
                title={$t('toolbar.notate_title')}
              >
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                  <circle cx="7" cy="18" r="3"/>
                  <path d="M10 18V5l8-2v12"/>
                  <circle cx="15" cy="15" r="3"/>
                </svg>
                {$t('toolbar.notate')}
              </button>
            {/if}
            {#if !simpleMode}<button
              class="btn btn-ghost btn-sm shutdown-btn"
              on:click={() => dispatch('shutdownRequest')}
              use:midiLearn={{ disabled: simpleMode, onTrigger: () => dispatch('shutdownLearn') }}
              title={$t('toolbar.shutdown_title')}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M18.36 6.64a9 9 0 1 1-12.73 0"/>
                <line x1="12" y1="2" x2="12" y2="12"/>
              </svg>
              {$t('toolbar.shutdown')}
            </button>{/if}
          </div>
        </div>

        <!-- Single register view -->
        <!-- --stop-min-width op de container zodat ook .division (min-width in
             verticale modus) de ingestelde knopgrootte kan gebruiken;
             --stop-size-n is hetzelfde getal zonder eenheid (CSS-calc kan niet
             door een lengte delen) voor de vensterbreedte-schaling in styles.css -->
        <!-- Motor uit terwijl de audio loopt (0.8.90): het orgel geeft dan
             geen geluid — zeg dat, met de handeling erbij. -->
        {#if !secondary && !motorAan && audioRunning}
          <div class="motor-uit-melding" role="status">
            <span class="motor-uit-tekst">{$t('toolbar.motor_off_notice')}</span>
            <button class="btn btn-sm motor-uit-knop" on:click={() => zetMotor(true)}>{$t('toolbar.motor_turn_on')}</button>
          </div>
        {/if}
        {#if consoleStorageWarning}<div class="console-layout-notice" role="status">{consoleStorageWarning}</div>{/if}
        {#if consoleLayoutError || (savedConsoleLayout?.enabled && missingConsoleControls.length)}
          <div class="console-layout-notice" role="status">
            <span>{consoleLayoutError || $t('console_builder.missing_controls')} {$t('console_builder.fallback_layout')}</span>
            {#if !simpleMode && !secondary}<button class="btn btn-secondary btn-sm" on:click={() => dispatch('setView', 'consolebouwer')}>{$t('console_builder.open_builder')}</button>{/if}
          </div>
        {/if}
        {#if customConsoleActive}
          <ConsoleSurface fill
            layout={savedConsoleLayout} organInfo={consoleOrgan} pageId={consolePageId}
            on:pageChange={selectConsolePage}
            on:knobdown={(e) => knobPointerDown(e.detail.event, e.detail.groep, 0)}
            on:toggle={(e) => {
              if (knobDragJustEnded) return;
              if (e.detail.kind === 'tremulant') {
                const d = displayOrgan.divisions.find(d => d.name === e.detail.targetId);
                if (d) setTremActive(d, tremActive[d.name] !== true);
              } else dispatch(e.detail.kind === 'coupler' ? 'toggleCoupler' : 'toggleStop', e.detail.targetId);
            }}
            on:learn={(e) => {
              if (simpleMode) return;
              if (e.detail.kind === 'tremulant') {
                const i = displayOrgan.divisions.findIndex(d => d.name === e.detail.targetId);
                if (i >= 0) learnTremulantLfo(i);
              } else if (e.detail.kind === 'coupler') {
                const c = displayOrgan.couplers?.find(c => c.id === e.detail.targetId);
                if (c) showCouplerContextMenuAt(c.midi_action_code);
              } else {
                const s = displayOrgan.divisions.flatMap(d => d.stops).find(s => s.id === e.detail.targetId);
                if (s) showStopContextMenuAt(s.midi_action_code);
              }
            }}
          >
          <div class="console-auxiliary">
            {#each displayOrgan.divisions.filter(d => !d.__toy_division) as division}
              {@const tremDivIdx = displayOrgan.divisions.findIndex(d => d.name === division.name)}
              {@const tremLos = (division.stops.some(s => s.has_tremulant) || tremLfoEnabled[division.name]) && !placedTremulants.has(division.name)}
              {#if isSwellEnabled(division.name, swellEnabled) || tremLos}
                <div class="console-auxiliary-group">
                  <span>{division.display_name || division.name}</span>
                  {#if isSwellEnabled(division.name, swellEnabled)}
                    <label use:midiLearn={{ disabled: simpleMode, onTrigger: () => learnSwellPedal(division.name) }}>
                      {$t('a11y.swell_pedal')}
                      <input type="range" min="0" max="100" value={Math.round((divisionVolumes[division.name] ?? 1) * 100)}
                        on:input={(e) => setSwellLevel(division.name, Number(e.currentTarget.value) / 100)} />
                    </label>
                  {/if}
                  {#if tremLos}
                    <button class="btn btn-secondary btn-sm" class:active={tremActive[division.name] === true}
                      data-knob-div={TREM_GROEP + division.name} data-knob-idx={0}
                      on:pointerdown={(e) => knobPointerDown(e, TREM_GROEP + division.name, 0)}
                      on:click={() => { if (!knobDragJustEnded) setTremActive(division, tremActive[division.name] !== true); }}
                      use:midiLearn={{ disabled: simpleMode, onTrigger: () => { if (tremDivIdx >= 0) learnTremulantLfo(tremDivIdx); } }}
                      aria-pressed={tremActive[division.name] === true}>{$t('stops.tremulant')}</button>
                  {/if}
                </div>
              {/if}
            {/each}
            {#each displayOrgan.divisions.filter(d => d.__toy_division) as division}
              <div class="console-auxiliary-group"><span>{division.display_name}</span>
                {#each division.stops as stop, stopIdx}<button class="btn btn-secondary btn-sm" aria-pressed={stop.drawn}
                  data-knob-div={division.name} data-knob-idx={stopIdx} on:pointerdown={(e) => knobPointerDown(e, division.name, stopIdx)}
                  on:click={() => { if (!knobDragJustEnded) zetToy(stop.__toy_name, !toysAan[stop.__toy_name]); }}>{stop.name}</button>{/each}
              </div>
            {/each}
          </div>
          </ConsoleSurface>
        {:else}
        <div class="divisions-container" bind:this={divisionsEl} bind:clientHeight={divisionsH} class:divisions-vertical={mainLayout === 'vertical'} style="--stop-min-width: {stopSize}px; --stop-size-n: {stopSize}; --stop-h: {stopHeight}px">
          {#each selectedDivisions.map(name => displayOrgan.divisions.find(d => d.name === name)).filter(Boolean) as division}
            {@const tremDivIdx = displayOrgan.divisions.findIndex(d => d.name === division.name)}
            <!-- In de kolommenweergave is een werk precies zo breed als het
                 aan kolommen nodig heeft, en is elke kolom één knop breed. -->
            <div
              class="division"
              role="group"
              aria-label="{division.display_name || division.name} — {division.stops.length} {$t('a11y.registers') || 'registers'}"
              style={mainLayout === 'vertical' ? (divisieStijlen[division.name] || '') : ''}>
              <!-- 0.8.98 (Piotr-feedback): MIDI-kanaal leren via rechtsklik of
                   2 seconden vasthouden op de klaviernaam, zonder extra knopje.
                   use:midiLearn verzorgt beide gebaren uniform. -->
              <div class="division-header division-header-compact"
                   use:midiLearn={{ disabled: simpleMode, pressDelayMs: 2000, onTrigger: () => learnChannel(division.name) }}
                   title={simpleMode ? undefined : $t('settings.midi_learn_division')}
                   class:learning={learningDivision === division.name}>
                <div class="division-name">{division.display_name || division.name}</div>
                {#if isSwellEnabled(division.name, swellEnabled)}
                  <!-- Zweltrede inleren vanuit het orgelscherm (0.9.12): rechtsklik
                       op de ledstrook — of 2 seconden vasthouden op touch —
                       opent dezelfde "trede dicht / trede open"-dialoog die
                       vroeger alleen in Instellingen te vinden was. Touch wordt
                       hier gestopt zodat de channel-leer op de klaviernaam niet
                       óók afgaat. -->
                  <div class="swell-leds"
                       class:learning={learningSwellDivision === division.name}
                       on:touchstart|stopPropagation
                       use:midiLearn={{ disabled: simpleMode, pressDelayMs: 2000, onTrigger: () => learnSwellPedal(division.name) }}
                       title={simpleMode ? undefined : $t('settings.midi_swell_learn_hint')}
                       role="group"
                       aria-label="{$t('a11y.swell_pedal') || 'Zweltrede'} {division.display_name || division.name}: {Math.round((divisionVolumes[division.name] ?? 1.0) * 100)}%">
                    {#each Array(10) as _, i}
                      <span
                        class="swell-led"
                        class:active={i < Math.round((divisionVolumes[division.name] ?? 1.0) * 10)}
                        on:click|stopPropagation={() => setSwellLevel(division.name, (i + 1) / 10)}
                        on:keypress={(e) => e.key === 'Enter' && setSwellLevel(division.name, (i + 1) / 10)}
                        role="button"
                        tabindex="0"
                        aria-label="{$t('a11y.swell_pedal') || 'Zweltrede'} {division.display_name || division.name} {(i + 1) * 10}%"
                        aria-pressed={i < Math.round((divisionVolumes[division.name] ?? 1.0) * 10)}
                        title="{(i + 1) * 10}%"
                      ></span>
                    {/each}
                  </div>
                {/if}
              </div>
              <div
                class="stops-grid"
                class:stops-vertical={mainLayout === 'vertical'}
                class:knobs-round={knobShape === 'round'}
                class:stops-flat={stopHeight < STOP_FLAT_ONDER}
                class:knob-dragging={!!(knobDrag && knobDrag.active && knobDrag.mode === 'reorder' && knobDrag.div === division.name)}
                style="--stop-min-width: {stopSize}px; --stop-size-n: {stopSize}; --stop-h: {stopHeight}px"
              >
                {#each division.stops as stop, stopIdx}
                  {@const name = cleanStopName(stop)}
                  <button
                    class="stop-knob groep-{stopGroupOverride[stop.id] || stop.groep || 'overig'}"
                    style={knopHoogteStijl}
                    class:engaged={stop.drawn}
                    class:has-midi={stopMidiBindings[stop.midi_action_code] > 0}
                    class:dragging={!!(knobDrag && knobDrag.active && knobDrag.mode === 'reorder' && knobDrag.div === division.name && knobDrag.fromIdx === stopIdx)}
                    class:drag-target={!!(knobDrag && knobDrag.active && knobDrag.mode === 'reorder' && knobDrag.div === division.name && knobDrag.overIdx === stopIdx && knobDrag.fromIdx !== stopIdx)}
                    data-knob-div={division.name}
                    data-knob-idx={stopIdx}
                    on:pointerdown={(e) => knobPointerDown(e, division.name, stopIdx)}
                    on:click={() => { if (knobDragJustEnded) return;
                      if (stop.__toy) { zetToy(stop.__toy_name, !toysAan[stop.__toy_name]); }
                      else dispatch('toggleStop', stop.id);
                    }}
                    use:midiLearn={{ disabled: simpleMode, onTrigger: () => showStopContextMenuAt(stop.midi_action_code) }}
                    title="{name}{stop.regel ? ' ' + stop.regel : ''}"
                    aria-label="{stop.name} {stop.regel || ''} — {stop.drawn ? $t('stops.drawn') : $t('stops.not_drawn')}"
                    aria-pressed={stop.drawn}
                  >
                    <span class="stop-name" style="{stopNameStyle(name)}">{name}</span>
                    {#if stop.regel || stop.pitch_feet}
                      <span class="stop-pitch">{(stopHeight < STOP_FLAT_ONDER ? stop.regelKort : stop.regel) || formatPitch(stop.pitch_feet)}</span>
                    {/if}
                  </button>
                {/each}
                {#if division.stops.some(s => s.has_tremulant) || tremLfoEnabled[division.name]}
                  <button
                    class="stop-knob tremulant"
                    style={knopHoogteStijl}
                    class:engaged={tremActive[division.name] === true}
                    class:has-midi={tremDivIdx >= 0 && tremLfoMidiBindings[ACTION_TREM_LFO_BASE + tremDivIdx] > 0}
                    data-knob-div={TREM_GROEP + division.name}
                    data-knob-idx={0}
                    on:pointerdown={(e) => knobPointerDown(e, TREM_GROEP + division.name, 0)}
                    on:click={() => { if (!knobDragJustEnded) setTremActive(division, tremActive[division.name] !== true); }}
                    use:midiLearn={{ disabled: simpleMode, onTrigger: () => { if (tremDivIdx >= 0) learnTremulantLfo(tremDivIdx); } }}
                    aria-label="{$t('stops.tremulant')} {division.name} — {tremActive[division.name] === true ? $t('stops.drawn') : $t('stops.not_drawn')}"
                    aria-pressed={tremActive[division.name] === true}
                  >
                    <span class="stop-name">{$t('stops.tremulant')}</span>
                  </button>
                {/if}
                <!-- Koppelknoppen (alleen zichtbare) -->
                {#if couplerPlacement === 'division'}
                  {#each koppelsVanGroep(displayOrgan.couplers, visibleCouplers, division.name, couplerPlacement, stopOrder) as coupler, koppelIdx (coupler.id)}
                    <button
                      class="stop-knob coupler coupler-knob"
                      style={knopHoogteStijl}
                      class:engaged={coupler.active}
                      class:has-midi={couplerMidiBindings[coupler.midi_action_code] > 0}
                      class:dragging={!!(knobDrag && knobDrag.active && knobDrag.mode === 'reorder' && knobDrag.div === koppelSleutel(division.name) && knobDrag.fromIdx === koppelIdx)}
                      class:drag-target={!!(knobDrag && knobDrag.active && knobDrag.mode === 'reorder' && knobDrag.div === koppelSleutel(division.name) && knobDrag.overIdx === koppelIdx && knobDrag.fromIdx !== koppelIdx)}
                      data-knob-div={koppelSleutel(division.name)}
                      data-knob-idx={koppelIdx}
                      on:pointerdown={(e) => knobPointerDown(e, koppelSleutel(division.name), koppelIdx)}
                      on:click={() => { if (!knobDragJustEnded) dispatch('toggleCoupler', coupler.id); }}
                      use:midiLearn={{ disabled: simpleMode, onTrigger: () => showCouplerContextMenuAt(coupler.midi_action_code) }}
                      title={coupler.name.replace(/\n/g, ' ')}
                      aria-label="{coupler.name.replace(/\n/g, ' ')} — {coupler.active ? $t('stops.drawn') : $t('stops.not_drawn')}"
                      aria-pressed={coupler.active}
                    >
                      {#each coupler.name.split('\n') as line}
                        <span class="coupler-line">{line}</span>
                      {/each}
                    </button>
                  {/each}
                {/if}
                <!-- (0.8.75) In-divisie-plaatsing van speelgoed vervallen:
                     speelgoed heeft nu een eigen virtuele divisie. -->
              </div>
            </div>
          {/each}
        </div>
        <!-- Koppelbalk: alle zichtbare koppels gegroepeerd per klavier -->
        {#if couplerBarGroups.length > 0}
          <div class="coupler-bar" role="group" aria-label={$t('couplers.title')}>
            {#each couplerBarGroups as grp (grp.division)}
              <div class="coupler-bar-group">
                <span class="coupler-bar-title">{grp.division}</span>
                {#each grp.couplers as coupler, koppelIdx (coupler.id)}
                  <button
                    class="coupler-bar-btn"
                    class:engaged={coupler.active}
                    class:has-midi={couplerMidiBindings[coupler.midi_action_code] > 0}
                    class:dragging={!!(knobDrag && knobDrag.active && knobDrag.mode === 'reorder' && knobDrag.div === koppelSleutel(grp.division) && knobDrag.fromIdx === koppelIdx)}
                    class:drag-target={!!(knobDrag && knobDrag.active && knobDrag.mode === 'reorder' && knobDrag.div === koppelSleutel(grp.division) && knobDrag.overIdx === koppelIdx && knobDrag.fromIdx !== koppelIdx)}
                    data-knob-div={koppelSleutel(grp.division)}
                    data-knob-idx={koppelIdx}
                    on:pointerdown={(e) => knobPointerDown(e, koppelSleutel(grp.division), koppelIdx)}
                    on:click={() => { if (!knobDragJustEnded) dispatch('toggleCoupler', coupler.id); }}
                    use:midiLearn={{ disabled: simpleMode, onTrigger: () => showCouplerContextMenuAt(coupler.midi_action_code) }}
                    title={couplerLabel(coupler)}
                    aria-pressed={coupler.active}
                  >{couplerLabel(coupler)}</button>
                {/each}
              </div>
            {/each}
          </div>
        {/if}
        {/if}
        <!-- In secundaire vensters consumeert de SetzerBar GEEN MIDI-triggers:
             alleen het hoofdvenster leest het (consumerende) trigger-kanaal,
             anders worden presets/acties dubbel toegepast. -->
        <SetzerBar
          organInfo={displayOrgan}
          {simpleMode}
          consumeMidiTriggers={!secondary}
          {volume}
          on:volumeChange={(e) => onSetzerVolume(e.detail)}
          on:externalAction={(e) => handleExternalAction(e.detail.actionCode)}
          on:learnCrescendo={() => learnPedalFlow('crescendo')}
          on:presetsChanged={() => dispatch('refreshMidiMappings')}
        />
      </div>

    {:else if activeView === 'consolebouwer' && organInfo && !simpleMode && !secondary}
      {#if !consoleLayoutLoaded}
        <div class="loading-container" role="status"><div class="spinner"></div>{$t('console_builder.loading')}</div>
      {:else if consoleLayoutError && !rawConsoleLayout}
        <div class="console-layout-notice" role="alert">
          <span>{consoleLayoutError}</span>
          <button class="btn btn-secondary" on:click={() => readConsoleLayout(organInfo.id, organLoadEpoch)}>{$t('console_builder.retry_load')}</button>
          <button class="btn btn-secondary" on:click={resetSavedConsoleLayout}>{$t('console_builder.reset_saved_layout')}</button>
        </div>
      {:else}
        {#key `${organInfo.id}::${organLoadEpoch}::${consoleLayoutRevision}`}
          <ConsoleBuilder bind:this={consoleBuilder} {organInfo} initialLayout={rawConsoleLayout} {organLoadEpoch}
            on:saved={consoleLayoutSaved} on:dirty={(e) => consoleDraftDirty = e.detail} on:saving={(e) => consoleSaving = e.detail} />
        {/key}
      {/if}

    <!-- ========== INSTELLINGEN VIEW ========== -->
    {:else if activeView === 'orgel-instellingen' && !simpleMode && displayOrgan}
      <div class="instellingen-view">
        <nav class="instellingen-nav" aria-label={$t('settings.nav_label')}>
          <button class="instellingen-nav-knop" class:actief={instTabOrgel === 'klank'} on:click={() => zetInstTabOrgel('klank')}>{$t('settings.nav_klank')}</button>
          {#if !secondary}<button class="instellingen-nav-knop" class:actief={instTabOrgel === 'laden'} on:click={() => zetInstTabOrgel('laden')}>{$t('settings.nav_laden')}</button>{/if}
          <button class="instellingen-nav-knop" class:actief={instTabOrgel === 'crescendo'} on:click={() => zetInstTabOrgel('crescendo')}>{$t('settings.nav_crescendo')}</button>
          <button class="instellingen-nav-knop" class:actief={instTabOrgel === 'weergave'} on:click={() => zetInstTabOrgel('weergave')}>{$t('settings.nav_registersortering')}</button>
          <button class="instellingen-nav-knop" class:actief={instTabOrgel === 'midi'} on:click={() => zetInstTabOrgel('midi')}>{$t('settings.nav_routing')}</button>
          <button class="instellingen-nav-knop" class:actief={instTabOrgel === 'alles'} on:click={() => zetInstTabOrgel('alles')}>{$t('settings.nav_alles')}</button>
        </nav>
        <div class="instellingen-columns" class:enkel={instTabOrgel !== 'alles'}>

          <!-- Kolom 1: Master, Reverb, EQ, Wind, Crescendo, Register Sort, Beheer -->
          <div class="instellingen-section">
            <!-- Master Volume, Reverb & Tuning -->
            {#if organInfo?.acoustics}
            <!-- Akoestische configuratie van de set (0.8.92): JM-ACOUSTICS.json -->
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'klank' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-settings-acoustics">{$t('acoustics.title')}</h3>
              {#if organInfo.acoustics.error}
                <p class="settings-hint" style="color: var(--warning, #d9a441);">{$t('acoustics.error').replace('{error}', organInfo.acoustics.error)}</p>
              {:else}
                <p class="settings-hint">{$t('acoustics.summary')
                  .replace('{enclosures}', organInfo.acoustics.enclosures.length)
                  .replace('{ranks}', organInfo.acoustics.ranks)
                  .replace('{bound}', organInfo.acoustics.bound_pipes)
                  .replace('{irs}', organInfo.acoustics.impulse_responses.length)
                  .replace('{mix}', organInfo.acoustics.mix_groups)
                  .replace('{outputs}', organInfo.acoustics.outputs)
                  .replace('{effects}', organInfo.acoustics.effect_registers)}</p>
                {#if organInfo.acoustics.spatial_active}
                  <p class="settings-hint" data-testid="ruimte-actief">{$t('acoustics.spatial_active')}</p>
                {:else if organInfo.acoustics.spatial_error}
                  <p class="settings-hint" style="color: var(--warning, #d9a441);">{$t('acoustics.spatial_error').replace('{error}', organInfo.acoustics.spatial_error)}</p>
                {:else}
                  <p class="settings-hint">{$t('acoustics.not_active')}</p>
                {/if}
                {#if organInfo.acoustics.impulse_responses.length}
                  <div class="swell-config-row"><span class="swell-config-label">{$t('acoustics.ir_title')}</span></div>
                  {#each organInfo.acoustics.impulse_responses as ir (ir.id)}
                    <div class="swell-config-row">
                      <span class="swell-config-label" title={ir.path}>{ir.name} · {ir.channels}ch · {ir.seconds.toFixed(1)} s</span>
                      <button class="btn btn-secondary btn-sm" on:click={() => useAcousticsIr(ir)} disabled={!ir.exists}>
                        {reverbType === 'convolution' && reverbIrPath === ir.path ? $t('acoustics.ir_in_use') : $t('acoustics.use_ir')}
                      </button>
                    </div>
                  {/each}
                  <p class="settings-hint">{$t('acoustics.ir_hint')}</p>
                {/if}
              {/if}
              {#if organInfo.acoustics.warnings?.length}
                <details>
                  <summary class="settings-hint">{$t('acoustics.warnings')} ({organInfo.acoustics.warnings.length})</summary>
                  {#each organInfo.acoustics.warnings as w}<p class="settings-hint">{w}</p>{/each}
                </details>
              {/if}
            </div>
            {/if}
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'klank' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-settings-master">{$t('settings.master')}</h3>
              <div class="slider-control">
                <div class="slider-header">
                  <span class="slider-label">{$t('settings.master_volume')}</span>
                  <span class="slider-value">{volume} dB</span>
                </div>
                <input
                  type="range"
                  min="-40"
                  max="20"
                  step="1"
                  bind:value={volume}
                  on:input={onVolumeChange}
                />
              </div>
              {#if organInfo?.id?.toLowerCase().endsWith('.jmorgan')}
                <p class="settings-hint">De stemming van dit project volgt de broninstellingen in de Orgelbouwer. Het oorspronkelijke temperament en bewuste zwevingen blijven behouden.</p>
                <button class="btn btn-secondary btn-sm" on:click={() => dispatch('setView', 'orgelbouwer')}>Stemming per bron aanpassen</button>
              {:else}
              <div class="slider-control">
                <div class="slider-header">
                  <span class="slider-label">{$t('settings.temperament')}</span>
                </div>
                <select
                  class="temperament-select"
                  bind:value={selectedTemperament}
                  on:change={onTemperamentChange}
                >
                  {#each temperaments as tp, i}
                    <option value={i}>{tp.names?.[$locale] ?? tp.nameDutch ?? tp.name}</option>
                  {/each}
                </select>
                <!-- Hertemperen op gemeten pijptoonhoogte: indicator + uitleg per modus -->
                <div class="temperament-hint">
                  {#if organInfo?.retune_pipes > 0}
                    {$t('settings.temperament_measured')
                      .replace('{n}', Number(organInfo.retune_pipes).toLocaleString($locale))
                      .replace('{total}', Number(organInfo.retune_total).toLocaleString($locale))}
                  {:else}
                    {$t('settings.temperament_no_measured')}
                  {/if}
                  <br/>
                  {temperaments[selectedTemperament]?.original ? $t('settings.temperament_original_hint') : $t('settings.temperament_retune_hint')}
                </div>
              </div>
              <div class="slider-control">
                <div class="slider-header">
                  <span class="slider-label">{$t('settings.temperament_fine_tune')}</span>
                  <span class="slider-value">{fineTune > 0 ? '+' : ''}{fineTune} cent</span>
                </div>
                <input
                  type="range"
                  min="-50"
                  max="50"
                  step="1"
                  bind:value={fineTune}
                  on:input={onTemperamentChange}
                />
              </div>
              <!-- Custom temperament editor -->
              <button class="btn btn-secondary btn-sm" style="margin-top: 0.3rem;"
                on:click={() => { showCustomTemperament = !showCustomTemperament; if (showCustomTemperament) customCents = [...(temperaments[selectedTemperament]?.cents || [0,0,0,0,0,0,0,0,0,0,0,0])]; }}>
                {showCustomTemperament ? $t('settings.temperament_custom_close') : $t('tuning.custom_open')}
              </button>
              <!-- Scala-bestand (.scl) laden als eigen stemming (0.9.14).
                   Wereldwijde standaard voor historische en microtonale
                   stemmingen; GrandOrgue kent dit niet, wij nu wel. -->
              <button class="btn btn-secondary btn-sm" style="margin-top: 0.3rem; margin-left: 0.3rem;"
                on:click={laadScalaStemming}
                title={$t('temperaments.scala_load_hint')}>
                {$t('temperaments.scala_load')}
              </button>
              {#if showCustomTemperament}
                <div class="custom-temperament-grid">
                  {#each noteNames as noteName, i}
                    <div class="custom-temp-row">
                      <span class="custom-temp-note">{noteName}</span>
                      <input type="number" step="0.1" min="-50" max="50"
                        bind:value={customCents[i]}
                        on:input={applyCustomCents}
                        class="custom-temp-input"
                      />
                      <span class="custom-temp-unit">ct</span>
                    </div>
                  {/each}
                  <button class="btn btn-primary btn-sm" style="margin-top: 0.3rem; width: 100%;" on:click={saveCustomTemperament}>
                    {$t('tuning.save_as_preset')}
                  </button>
                </div>
              {/if}
              {/if}
            </div>

            <!-- Reverb -->
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'klank' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title">{$t('settings.reverb')}</h3>
              {#if natteSampleset}
                <!-- De set heeft zijn eigen akoestiek; kunstmatige galm is hier
                     smaak, geen noodzaak. Eén knop om alles weer af te zetten. -->
                <p class="settings-hint" style="margin: 0 0 0.4rem;">
                  {$t('reverb.recorded_room_hint').replace('{n}', organInfo.release_pipes)}
                </p>
                {#if reverb > 0}
                  <button class="btn btn-sm" style="margin-bottom: 0.5rem;" on:click={reverbTerugNaarOpname}>
                    {$t('reverb.back_to_recording')}
                  </button>
                {/if}
              {/if}
              {#if organInfo?.acoustics?.spatial_active}
                <!-- De set levert de galm en de routes; alleen de menging is hier te kiezen. -->
                <p class="settings-hint" style="margin: 0 0 0.4rem;">{$t('acoustics.spatial_active')}</p>
              {:else}
              <!-- Type selector -->
              <div class="reverb-type-selector">
                <button class="btn btn-sm" class:btn-active={reverbType === 'convolution'} on:click={() => switchReverbType('convolution')}>{$t('settings.reverb_type_convolution')}</button>
                <button class="btn btn-sm" class:btn-active={reverbType === 'algorithmic'} on:click={() => switchReverbType('algorithmic')}>{$t('settings.reverb_type_algorithmic')}</button>
              </div>
              {/if}

              <!-- Mix slider (shared) -->
              <div class="slider-control">
                <div class="slider-header">
                  <span class="slider-label">{$t('settings.reverb_mix')}</span>
                  <span class="slider-value">{reverb}%</span>
                </div>
                <input type="range" min="0" max="100" step="1"
                  bind:value={reverb}
                  on:input={() => { onReverbChange(); if (reverbType === 'algorithmic') updateAlgorithmicReverb(); }}
                />
              </div>

              {#if organInfo?.acoustics?.spatial_active}
                <!-- Geen eigen impulsrespons of ruimte naast die van de set. -->
              {:else if reverbType === 'convolution'}
                <div class="reverb-ir-control">
                  <button class="midi-learn-btn" on:click={loadReverbIR}>
                    {reverbIrLoaded ? $t('settings.reverb_ir_change') : $t('settings.reverb_ir_load')}
                  </button>
                  {#if reverbIrLoaded}
                    <span class="reverb-ir-name" title={reverbIrName}>{reverbIrName}</span>
                  {/if}
                </div>
              {:else}
                <!-- Preset selector -->
                <div class="slider-control" style="margin-bottom: 0.5rem;">
                  <div class="slider-header">
                    <span class="slider-label">{$t('reverb.preset')}</span>
                  </div>
                  <select class="reverb-preset-select" bind:value={reverbPreset} on:change={() => applyReverbPreset(reverbPreset)}>
                    {#each reverbPresets as p, i}
                      <option value={i}>{p.name}</option>
                    {/each}
                    <option value={-1}>{$t('reverb.custom_per_organ')}</option>
                  </select>
                </div>
                {#if reverbPreset === -1}
                  <!-- Eigen preset: vrij instelbaar met schuiven; de waarden worden
                       per orgel vastgelegd. Vaste presets tonen geen schuiven. -->
                  <div class="swell-config-sliders">
                    <div class="swell-config-row">
                      <span class="swell-config-label">RT60</span>
                      <input type="range" min="3" max="150" step="1"
                        value={reverbRt60 * 10}
                        on:input={(e) => { reverbRt60 = parseInt(e.target.value) / 10; updateAlgorithmicReverb(); }}
                      />
                      <span class="swell-config-value">{reverbRt60.toFixed(1)}s</span>
                    </div>
                    <div class="swell-config-row">
                      <span class="swell-config-label">{$t('settings.reverb_pre_delay')}</span>
                      <input type="range" min="0" max="150" step="5"
                        bind:value={reverbPreDelay}
                        on:input={() => updateAlgorithmicReverb()}
                      />
                      <span class="swell-config-value">{reverbPreDelay}ms</span>
                    </div>
                    <div class="swell-config-row">
                      <span class="swell-config-label">{$t('settings.reverb_damping')}</span>
                      <input type="range" min="0" max="95" step="5"
                        bind:value={reverbDamping}
                        on:input={() => updateAlgorithmicReverb()}
                      />
                      <span class="swell-config-value">{reverbDamping}%</span>
                    </div>
                    <div class="swell-config-row">
                      <span class="swell-config-label">{$t('settings.reverb_room_size')}</span>
                      <input type="range" min="30" max="300" step="10"
                        bind:value={reverbRoomSize}
                        on:input={() => updateAlgorithmicReverb()}
                      />
                      <span class="swell-config-value">{reverbRoomSize}%</span>
                    </div>
                  </div>
                {:else}
                  <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--text-muted); line-height: 1.35;">
                    {$t('reverb.fixed_room_hint')}
                  </p>
                {/if}
              {/if}

              <!-- Natuurlijke uitklank: hoe de galm in de opnamen na korte noten uitsterft. Werkt meteen, per orgel. -->
              {#if orgelVlaggen}
              <label class="swell-toggle" style="margin-top:0.75rem;" title={$t('settings.natuurlijke_uitklank_hint')}>
                <input type="checkbox" data-testid="natuurlijke-uitklank" checked={orgelVlaggen.natuurlijke_uitklank}
                  on:change={(e) => zetOrgelVlag('natuurlijke_uitklank', e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.natuurlijke_uitklank')}</span>
              </label>
              <p class="settings-hint" style="margin: 0.2rem 0 0;">{$t('settings.natuurlijke_uitklank_hint')}</p>
              {/if}

              <!-- Nagalm inkorten: uitklanklengte van de loslaat-opnamen. Uit = de opname speelt voluit. -->
              <div class="swell-config-row" style="margin-top:0.75rem;" title={$t('settings.uitklank_title')}>
                <span class="swell-config-label">{$t('settings.uitklank')}</span>
                <input
                  type="range" min="0" max="80" step="1" data-testid="uitklank"
                  value={Math.round(uitklankMs / 100)}
                  on:input={(e) => zetUitklank(e.target.value)}
                  style="flex:1;"
                />
                <span class="swell-config-value" style="min-width:4.5rem; text-align:right;">
                  {uitklankMs > 0 ? (uitklankMs / 1000).toLocaleString($locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) + ' s' : $t('settings.uitklank_off')}
                </span>
                <button class="btn btn-ghost btn-xs" style="margin-left:0.4rem;"
                        on:click={() => zetUitklank(0)}
                        title={$t('settings.uitklank_off_title')}>
                  {$t('settings.uitklank_off')}
                </button>
              </div>
              <p class="settings-hint" style="margin: 0.2rem 0 0;">{$t('settings.uitklank_hint')}</p>
            </div>

            <!-- Parametric EQ -->
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'klank' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title">{$t('settings.equalizer_organ')}</h3>
              <p class="settings-hint" style="margin:0 0 0.4rem;">{$t('settings.equalizer_organ_hint')}</p>
              <div style="display:flex; align-items:center; gap:0.5rem;">
                <label class="swell-toggle">
                  <input type="checkbox" bind:checked={eqEnabled} on:change={updateEq} />
                  <span class="swell-toggle-label">{$t('settings.eq_enabled')}</span>
                </label>
                <button
                  class="btn btn-ghost btn-sm"
                  class:learning={globalLearningAction === ACTION_EQ_ENABLE}
                  on:click={() => learnGlobalAction(ACTION_EQ_ENABLE)}
                  disabled={globalLearningAction !== null && globalLearningAction !== ACTION_EQ_ENABLE}
                  title={$t('eq.learn_enable_title').replace('{n}', globalMidiBindings[ACTION_EQ_ENABLE] || 0)}
                  style="font-size:0.7rem; padding:0.2rem 0.5rem; border:1px solid {globalMidiBindings[ACTION_EQ_ENABLE] > 0 ? 'var(--midi-indicator)' : 'var(--accent-soft-2)'};"
                >
                  {#if globalLearningAction === ACTION_EQ_ENABLE}
                    <span class="learning-indicator"></span>{$t('midi.learning_wait')}
                  {:else}
                    {$t('midi.learn_short').replace('{count}', globalMidiBindings[ACTION_EQ_ENABLE] || 0).replace('{max}', 4)}
                  {/if}
                </button>
              </div>
              {#if eqEnabled}
                <div style="margin-top:0.5rem; display:flex; flex-direction:column; gap:0.5rem;">
                  <div style="display:flex; flex-wrap:wrap; gap:0.3rem; margin-bottom:0.5rem; align-items:center;">
                    <span class="audio-select-label">{$t('eq.profile')}</span>
                    {#each eqProfielen as prof (prof.id)}
                      <button class="btn btn-sm" on:click={() => pasEqProfielToe(prof.id)}>{prof.label}</button>
                    {/each}
                  </div>
                  <EqBanden bands={eqBands} channelCount={audioChannelCount} unit={eqBwUnit} sampleRate={sampleRate || 48000} enabled={eqEnabled}
                    preampDb={eqPreampDb} preampAuto={eqPreampAuto} preampEffectief={eqPreampEffectief} preampAutoWaarde={eqPreampAutoWaarde}
                    strength={eqStrength} on:strength={(e) => setEqStrength(e.detail)}
                    on:change={onEqBandChange}
                    on:preamp={(e) => (e.detail.auto ? setEqPreampAuto(true) : (e.detail.db == null ? setEqPreampAuto(false) : setEqPreampDb(e.detail.db)))}
                    on:unit={(e) => setEqBwUnit(e.detail)}
                    on:add={(e) => addEqBand(e.detail)}
                    on:remove={(e) => removeEqBand(e.detail)} />
                </div>
              {/if}
            </div>

            <!-- Windmodel (per windgroep) -->
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'klank' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-settings-wind_system">{$t('settings.wind_system')}</h3>
              <p style="margin:0 0 0.6rem; font-size:0.74rem; color:var(--text-muted); line-height:1.5;">
                {$t('settings.wind_intro')}
              </p>
              <div class="swell-config-row" style="margin-bottom: 0.6rem;">
                <span class="swell-config-label" title={$t('wind.groups_count_title')}>{$t('settings.wind_groups_count')}</span>
                <select
                  style="flex:1; font-size:0.85rem; padding:0.3rem 0.5rem; background:var(--bg-elevated); border:1px solid var(--accent-soft-2); border-radius:var(--radius-sm); color:var(--text);"
                  value={numWindGroups}
                  on:change={(e) => onNumWindGroupsChange(e.target.value)}
                >
                  {#each [1,2,3,4,5,6,7,8] as n}
                    <option value={n}>{n}</option>
                  {/each}
                </select>
              </div>
              <p style="margin:0 0 0.6rem; font-size:0.72rem; color:var(--text-muted); line-height:1.4;">
                {$t('settings.wind_groups_hint')}
              </p>

              <!-- Alleen groepen die ook echt divisies hebben: een lege groep
                   kan niets laten horen, en die stonden alleen maar in de weg. -->
              {#each divisiesPerWindGroep as divInGroup, gIdx}
                {#if divInGroup.length > 0}
                <div style="border-top:var(--border-subtle); padding:0.6rem 0;">
                  <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.35rem;">
                    <strong style="font-size:0.82rem;">{$t('settings.wind_group')} {gIdx + 1}</strong>
                    <span style="font-size:0.7rem; color:var(--text-muted);">
                      {divInGroup.map(d => d.name).join(', ')}
                    </span>
                  </div>
                  <label class="swell-toggle">
                    <input
                      type="checkbox"
                      checked={windGroupConfig[gIdx]?.enabled === true}
                      on:change={() => updateWindGroup(gIdx, { enabled: !(windGroupConfig[gIdx]?.enabled === true) })}
                    />
                    <span class="swell-toggle-label">{$t('settings.wind_enabled')}</span>
                  </label>
                  {#if windGroupConfig[gIdx]?.enabled === true}
                    <!-- Live meter: laat zien dát het werkt, en hoeveel. -->
                    <div class="swell-config-row" style="margin-top:0.45rem;">
                      <span class="swell-config-label" title={$t('wind.pressure_title')}>{$t('settings.wind_pressure')}</span>
                      <div style="flex:1; height:8px; background:var(--bg-elevated); border:1px solid var(--accent-soft-2); border-radius:4px; overflow:hidden;">
                        <div style="height:100%; width:{windMeters[gIdx].balk}%; background:{windMeters[gIdx].druk < 0.995 ? 'var(--accent)' : 'var(--accent-soft-2)'}; transition:width 0.12s linear;"></div>
                      </div>
                      <span class="swell-config-value">{(windMeters[gIdx].druk * 100).toFixed(1)}%</span>
                    </div>
                    <p style="margin:0.1rem 0 0.35rem; font-size:0.7rem; color:var(--text-muted); line-height:1.4;">
                      {$t('settings.wind_live')
                        .replace('{v}', windMeters[gIdx].stemmen)
                        .replace('{q}', windMeters[gIdx].verbruik.toFixed(1))
                        .replace('{c}', windMeters[gIdx].cent.toFixed(1))}
                    </p>
                    <!-- Laden van deze groep: de snelle laag, met de vastgehouden dip. -->
                    {#each divInGroup as d}
                      {@const di = (organInfo?.divisions || []).findIndex(x => x.name === d.name)}
                      {@const lade = windLaden[di]}
                      {#if lade}
                        <div class="swell-config-row" style="margin-top:0.15rem;" title={$t('wind.lade_title')}>
                          <span class="swell-config-label" style="font-size:0.7rem;">{d.name}</span>
                          <div style="flex:1; position:relative; height:6px; background:var(--bg-elevated); border:1px solid var(--accent-soft-2); border-radius:3px; overflow:hidden;">
                            <div style="height:100%; width:{lade.balk}%; background:var(--accent-soft-2); transition:width 0.1s linear;"></div>
                            <div style="position:absolute; top:0; bottom:0; left:{lade.dipPos}%; width:2px; background:var(--accent);"></div>
                          </div>
                          <span class="swell-config-value" style="font-size:0.68rem;">{lade.prestant.toFixed(1)} / {lade.fluit.toFixed(1)} ct</span>
                        </div>
                      {/if}
                    {/each}
                    <p style="margin:0.1rem 0 0.35rem; font-size:0.68rem; color:var(--text-muted); line-height:1.4;">
                      {$t('settings.wind_lade_hint')}
                    </p>
                    <div class="swell-config-sliders">
                      <div class="swell-config-row" title={$t('wind.reservoir_title')}>
                        <span class="swell-config-label">{$t('settings.wind_reservoir')}</span>
                        <input type="range" min="10" max="200" step="5"
                          value={(windGroupConfig[gIdx]?.reservoir ?? 0.5) * 100}
                          on:input={(e) => updateWindGroup(gIdx, { reservoir: parseInt(e.target.value) / 100 })}
                        />
                        <span class="swell-config-value">{((windGroupConfig[gIdx]?.reservoir ?? 0.5) * 100).toFixed(0)}%</span>
                      </div>
                      <div class="swell-config-row" title={$t('wind.damping_title')}>
                        <span class="swell-config-label">{$t('settings.wind_damping')}</span>
                        <input type="range" min="0" max="100" step="5"
                          value={(windGroupConfig[gIdx]?.damping ?? 0.5) * 100}
                          on:input={(e) => updateWindGroup(gIdx, { damping: parseInt(e.target.value) / 100 })}
                        />
                        <span class="swell-config-value">{((windGroupConfig[gIdx]?.damping ?? 0.5) * 100).toFixed(0)}%</span>
                      </div>
                      <div class="swell-config-row" title={$t('wind.max_loss_title')}>
                        <span class="swell-config-label">{$t('settings.wind_max_loss')}</span>
                        <input type="range" min="1" max="30" step="1"
                          value={windGroupConfig[gIdx]?.maxSag ?? 5}
                          on:input={(e) => updateWindGroup(gIdx, { maxSag: parseInt(e.target.value) })}
                        />
                        <span class="swell-config-value">{windGroupConfig[gIdx]?.maxSag ?? 5}%</span>
                      </div>
                    </div>
                    <p style="margin:0.25rem 0 0; font-size:0.7rem; color:var(--text-muted); line-height:1.4;">
                      {$t('settings.wind_max_loss_hint')
                        .replace('{c}', windMaxCent(windGroupConfig[gIdx]?.maxSag ?? 5))
                        .replace('{f}', windMaxCentFluit(windGroupConfig[gIdx]?.maxSag ?? 5))
                        .replace('{d}', windMaxDb(windGroupConfig[gIdx]?.maxSag ?? 5))}
                    </p>
                    <!-- Karakter: één keuze die alle diepten van de levende wind zet. -->
                    <div class="swell-config-row" style="margin-top:0.5rem;" title={$t('wind.karakter_title')}>
                      <span class="swell-config-label">{$t('settings.wind_karakter')}</span>
                      <select class="temperament-select" style="flex:1; font-size:0.8rem;"
                        value={windGroupConfig[gIdx]?.karakter ?? 1}
                        on:change={(e) => updateWindGroup(gIdx, { karakter: parseInt(e.target.value, 10) })}>
                        <option value={1}>{$t('settings.wind_karakter_hollands')}</option>
                        <option value={0}>{$t('settings.wind_karakter_neutraal')}</option>
                        <option value={2}>{$t('settings.wind_karakter_eigen')}</option>
                      </select>
                      {#if (windGroupConfig[gIdx]?.karakter ?? 1) !== 2}
                        <button class="btn btn-ghost btn-xs" title={$t('wind.voorkeuze_title')}
                          on:click={() => updateWindGroup(gIdx, WIND_VOORKEUZE[windGroupConfig[gIdx]?.karakter ?? 1])}>
                          {$t('settings.wind_voorkeuze')}
                        </button>
                      {/if}
                    </div>
                    {#if (windGroupConfig[gIdx]?.karakter ?? 1) === 2}
                      <div class="swell-config-sliders" style="margin-top:0.25rem;">
                        <div class="swell-config-row" title={$t('wind.stoot_title')}>
                          <span class="swell-config-label">{$t('settings.wind_stoot')}</span>
                          <input type="range" min="0" max="200" step="5"
                            value={(windGroupConfig[gIdx]?.stoot ?? 1.2) * 100}
                            on:input={(e) => updateWindGroup(gIdx, { stoot: parseInt(e.target.value) / 100 })}
                          />
                          <span class="swell-config-value">{((windGroupConfig[gIdx]?.stoot ?? 1.2) * 100).toFixed(0)}%</span>
                        </div>
                        <div class="swell-config-row" title={$t('wind.kanaal_title')}>
                          <span class="swell-config-label">{$t('settings.wind_kanaal')}</span>
                          <input type="range" min="0" max="100" step="5"
                            value={(windGroupConfig[gIdx]?.kanaal ?? 0.8) * 100}
                            on:input={(e) => updateWindGroup(gIdx, { kanaal: parseInt(e.target.value) / 100 })}
                          />
                          <span class="swell-config-value">{((windGroupConfig[gIdx]?.kanaal ?? 0.8) * 100).toFixed(0)}%</span>
                        </div>
                        <div class="swell-config-row" title={$t('wind.doffer_title')}>
                          <span class="swell-config-label">{$t('settings.wind_doffer')}</span>
                          <input type="range" min="0" max="100" step="5"
                            value={(windGroupConfig[gIdx]?.doffer ?? 0.7) * 100}
                            on:input={(e) => updateWindGroup(gIdx, { doffer: parseInt(e.target.value) / 100 })}
                          />
                          <span class="swell-config-value">{((windGroupConfig[gIdx]?.doffer ?? 0.7) * 100).toFixed(0)}%</span>
                        </div>
                        <div class="swell-config-row" title={$t('wind.verschil_title')}>
                          <span class="swell-config-label">{$t('settings.wind_verschil')}</span>
                          <input type="range" min="0" max="100" step="5"
                            value={(windGroupConfig[gIdx]?.verschil ?? 1.0) * 100}
                            on:input={(e) => updateWindGroup(gIdx, { verschil: parseInt(e.target.value) / 100 })}
                          />
                          <span class="swell-config-value">{((windGroupConfig[gIdx]?.verschil ?? 1.0) * 100).toFixed(0)}%</span>
                        </div>
                      </div>
                      <label class="swell-toggle" style="margin-top:0.25rem;" title={$t('wind.tongwerk_title')}>
                        <input type="checkbox" checked={windGroupConfig[gIdx]?.tongwerkApart !== false}
                          on:change={() => updateWindGroup(gIdx, { tongwerkApart: !(windGroupConfig[gIdx]?.tongwerkApart !== false) })} />
                        <span class="swell-toggle-label">{$t('settings.wind_tongwerk')}</span>
                      </label>
                    {/if}
                  {/if}
                </div>
                {/if}
              {/each}
            </div>

            <!-- Gedrag van de set per orgel (E1, D3, F7) -->
            {#if !secondary && orgelVlaggen}
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'klank' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title">{$t('settings.vlaggen_titel')}</h3>
              <p class="settings-hint" style="margin: 0 0 0.4rem;">{$t('settings.vlaggen_uitleg')}</p>
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('settings.niveaus_toepassen_hint')}>
                <input type="checkbox" checked={orgelVlaggen.niveaus_van_set} on:change={(e) => zetOrgelVlag('niveaus_van_set', e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.niveaus_toepassen')}</span>
              </label>
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('settings.overgangen_toepassen_hint')}>
                <input type="checkbox" checked={orgelVlaggen.overgangen_van_set} on:change={(e) => zetOrgelVlag('overgangen_van_set', e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.overgangen_toepassen')}</span>
              </label>
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('settings.koppels_volgen_set_hint')}>
                <input type="checkbox" checked={orgelVlaggen.koppels_volgen_set} on:change={(e) => zetOrgelVlag('koppels_volgen_set', e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.koppels_volgen_set')}</span>
              </label>
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('settings.koppels_klavier_hint')}>
                <input type="checkbox" checked={orgelVlaggen.koppels_klavier} on:change={(e) => zetOrgelVlag('koppels_klavier', e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.koppels_klavier')}</span>
              </label>
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('settings.windwerk_van_set_hint')}>
                <input type="checkbox" checked={orgelVlaggen.windwerk_van_set} on:change={(e) => zetOrgelVlag('windwerk_van_set', e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.windwerk_van_set')}</span>
              </label>
              {#if organInfo?.id?.toLowerCase().endsWith('.jmorgan')}
                <p class="settings-hint">Registers met een eigen bronwindnetwerk volgen ‘Windwerk van de set’ na herladen. De gewone windgroepen regelen registers zonder bronwindnetwerk.</p>
              {/if}
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('settings.tremulant_golf_van_set_hint')}>
                <input type="checkbox" checked={orgelVlaggen.tremulant_golf_van_set} on:change={(e) => zetOrgelVlag('tremulant_golf_van_set', e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.tremulant_golf_van_set')}</span>
              </label>
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('settings.galm_stereo_hint')}>
                <input type="checkbox" checked={orgelVlaggen.galm_stereo} on:change={async (e) => { await zetOrgelVlag('galm_stereo', e.target.checked); await applyReverbToBackend(); }} />
                <span class="swell-toggle-label">{$t('settings.galm_stereo')}</span>
              </label>
              {#if organInfo?.acoustics?.spatial_available}
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('acoustics.spatial_hint')}>
                <input type="checkbox" data-testid="ruimte-van-set" checked={orgelVlaggen.ruimte_van_set} on:change={(e) => zetOrgelVlag('ruimte_van_set', e.target.checked)} />
                <span class="swell-toggle-label">{$t('acoustics.spatial')}</span>
              </label>
              {/if}
              {#if organInfo?.acoustics?.linked_switches}
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('acoustics.switch_sounds_hint')}>
                <input type="checkbox" data-testid="schakelgeluiden-van-set" checked={orgelVlaggen.schakelgeluiden_van_set} on:change={(e) => zetOrgelVlag('schakelgeluiden_van_set', e.target.checked)} />
                <span class="swell-toggle-label">{$t('acoustics.switch_sounds')}</span>
              </label>
              {/if}
              <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('settings.staart_afkap_hint')}>
                <input type="checkbox" checked={orgelVlaggen.staart_afkap} on:change={(e) => zetOrgelVlag('staart_afkap', e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.staart_afkap')}</span>
              </label>
              <label class="swell-toggle" style="margin-bottom:0.4rem; opacity: {zwelkastVoorstel.length || orgelVlaggen.zwelkast_van_set ? 1 : 0.5};" title={$t(zwelkastVoorstel.length ? 'settings.zwelkast_van_set_hint' : 'settings.zwelkast_van_set_geen')}>
                <input type="checkbox" checked={orgelVlaggen.zwelkast_van_set} disabled={!zwelkastVoorstel.length && !orgelVlaggen.zwelkast_van_set} on:change={(e) => zetZwelkastVanSet(e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.zwelkast_van_set')}</span>
              </label>
              {#if zwelkastVoorstel.length}
                <p class="settings-hint" style="margin: -0.2rem 0 0.4rem 1.4rem; font-size: 0.68rem;">{$t('settings.zwelkast_van_set_lijst').replace('{lijst}', zwelkastVoorstel.map(v => `${v.division}: ${v.set_demping_db.toFixed(1)} dB, ${Math.round(v.set_kantelpunt_hz)} Hz`).join(' · '))}</p>
              {/if}
              <label class="swell-toggle" style="margin: 0 0 0.4rem 1.4rem; opacity: {orgelVlaggen.staart_afkap ? 1 : 0.5};" title={$t('settings.staart_drempel_hint')}>
                <span class="swell-toggle-label">{$t('settings.staart_drempel')}</span>
                <input type="number" min="-120" max="-60" step="1" style="width: 4.5rem; margin-left: 0.4rem;" value={staartDrempel} disabled={!orgelVlaggen.staart_afkap} on:change={(e) => zetStaartDrempel(e.target.value)} />
              </label>
              {#if vlaggenHerladen}
                <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--warning, #d9a441); line-height: 1.35;">{$t('settings.reload_hint')}</p>
              {/if}
            </div>
            {/if}

            <!-- Perspectieven en gestapelde ranks (0.7.38) -->
            {#if !secondary && ((organInfo?.perspectives?.length || 0) > 0 || (organInfo?.layered_stops || 0) > 0)}
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'laden' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-perspectives-title">{$t('perspectives.title')}</h3>
              {#if (organInfo?.layered_stops || 0) > 0}
                <p class="settings-hint" style="margin: 0 0 0.4rem;">{$t('perspectives.stacked_note').replace('{n}', organInfo.layered_stops)}</p>
              {/if}
              {#if perspectives.length > 0}
                <p class="settings-hint" style="margin: 0 0 0.4rem;">{$t('perspectives.desc')}</p>
                <label class="swell-toggle" style="margin-bottom:0.4rem;" title={$t('perspectives.keep_loaded_title')}>
                  <input type="checkbox" checked={laadAllePosities}
                    on:change={(e) => zetLaadAllePosities(e.target.checked)} />
                  <span class="swell-toggle-label">{$t('perspectives.keep_loaded')}</span>
                </label>
                {#each perspectives as p (p.name)}
                  <div class="slider-control">
                    <div class="slider-header">
                      <label class="swell-toggle" style="display:flex; align-items:center; gap:0.4rem;" title={$t('perspectives.enabled')}>
                        <input type="checkbox" checked={p.enabled} on:change={(e) => setPerspectiveEnabled(p.name, e.target.checked)} />
                        <span class="slider-label">{p.name}</span>
                      </label>
                      <span class="slider-value">
                        {$t('perspectives.pipes').replace('{n}', p.pipe_count)}
                        {#if p.loaded}
                          · {p.gain_db} dB
                        {:else}
                          · {$t('perspectives.not_loaded')} · {$t('perspectives.ram_hint').replace('{mb}', Math.round(p.pipe_count * 0.75))}
                        {/if}
                      </span>
                    </div>
                    <input
                      type="range"
                      min="-24"
                      max="6"
                      step="0.5"
                      value={p.gain_db}
                      disabled={!p.loaded}
                      title={$t('perspectives.gain')}
                      on:input={(e) => setPerspectiveGain(p.name, e.target.value)}
                    />
                  </div>
                {/each}
              {:else}
                <p class="settings-hint" style="margin: 0;">{$t('perspectives.none')}</p>
              {/if}
              {#if perspReloadHint}
                <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--warning, #d9a441); line-height: 1.35;">{$t('perspectives.reload_hint')}</p>
                <button class="btn btn-sm" style="margin-top: 0.3rem;" on:click={reloadCurrentOrgan}>{$t('perspectives.reload_now')}</button>
              {/if}
            </div>
            {/if}

            <!-- Registers niet laden (F2) -->
            {#if !secondary && registerLijst.length > 0}
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'laden' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-register-laden-title">{$t('settings.register_laden_title')}</h3>
              <p class="settings-hint" style="margin: 0 0 0.4rem;">{$t('settings.register_laden_desc')}</p>
              <p class="settings-hint" style="margin: 0 0 0.4rem;">{$t('settings.register_laden_totaal').replace('{nu}', formatGeheugen(registerTotaalNu) || '0 MB').replace('{keuze}', formatGeheugen(registerTotaalKeuze) || '0 MB').replace('{alles}', formatGeheugen(registerTotaalAlles) || '0 MB')}</p>
              <details>
                <summary style="cursor: pointer; font-size: 0.8rem;">{$t('settings.register_laden_kiezen').replace('{n}', registerLijst.length)}</summary>
                {#each registerGroepen as [divisie, regs] (divisie)}
                  <div style="margin-top: 0.5rem;">
                    <strong style="font-size: 0.78rem;">{divisie}</strong>
                    {#each regs as r (r.id)}
                      <label class="swell-toggle" style="display:flex; align-items:center; gap:0.4rem; font-size: 0.78rem;">
                        <input type="checkbox" checked={!registerUit.has(r.id)} on:change={(e) => zetRegisterUit(r.id, !e.target.checked)} />
                        <span>{r.naam}</span>
                        <span class="slider-value" style="margin-left:auto;">{formatGeheugen(r.bytes)}</span>
                      </label>
                    {/each}
                  </div>
                {/each}
              </details>
              <div style="display:flex; gap:0.4rem; margin-top: 0.5rem;">
                <button class="btn btn-sm" disabled={!registerGewijzigd} on:click={pasRegisterKeuzeToe}>{$t('settings.register_laden_toepassen')}</button>
                <button class="btn btn-ghost btn-sm" disabled={registerUit.size === 0} on:click={() => { registerUit = new Set(); }}>{$t('settings.register_laden_alles')}</button>
              </div>
            </div>
            {/if}

            <!-- Bijgeluiden (0.7.97): hoorbaar + motor-knop + volumeschuif. -->
            {#if !secondary && heeftBijgeluiden}
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'klank' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-background-title">{$t('background.title')}</h3>
              <p class="settings-hint" style="margin: 0 0 0.4rem;">{$t('background.desc')}</p>
              <ul style="margin: 0.2rem 0 0.4rem; padding-left: 1.1rem; font-size: 0.78rem;">
                {#each organInfo.background_sounds as b}
                  <li>
                    <span style="opacity: 0.75; margin-right: 0.3rem;">
                      {b.kind === 'blower' ? $t('background.blower') : $t('background.ambient')}
                    </span>
                    <code>{b.name}</code>
                  </li>
                {/each}
              </ul>
              <label style="display: flex; align-items: center; gap: 0.5rem; margin-top: 0.4rem; font-size: 0.78rem;">
                <span style="min-width: 5rem;">{$t('background.volume_total')}</span>
                <input type="range" min="0" max="2" step="0.01" value={bgGain}
                  on:input={(e) => zetBgGain(e.currentTarget.value)}
                  on:dblclick={() => zetBgGain(1)}
                  style="flex: 1;" />
                <span style="min-width: 3.5rem; text-align: right; opacity: 0.7;">{Math.round(bgGain * 100)}%</span>
                <button
                  class="btn btn-ghost btn-sm"
                  class:learning={miscLerenDoel === 'background_gain'}
                  style="padding: 0.1rem 0.4rem; font-size: 0.7rem;"
                  on:click={() => leerMiscCc('background_gain')}
                  title={miscBindingTekst('background_gain', miscCcBindings) || $t('toolbar.midi_learn')}
                >{miscLerenDoel === 'background_gain' ? '…' : (miscBindingTekst('background_gain', miscCcBindings) ? '●' : '↻')}</button>
              </label>
              {#if heeftBlower || heeftToetsklikken || heeftRegisterKlikken}
                <p class="settings-hint" style="margin: 0.5rem 0 0.1rem;">{$t('background.volume_split_hint')}</p>
                {#each [
                  { i: 0, show: heeftBlower, label: $t('background.motor_volume') },
                  { i: 1, show: heeftToetsklikken, label: $t('background.key_action_volume') },
                  { i: 2, show: heeftRegisterKlikken, label: $t('background.stop_action_volume') },
                ] as rij (rij.i)}
                  {#if rij.show}
                    <label class="mech-gain-rij" style="display: flex; align-items: center; gap: 0.5rem; margin-top: 0.25rem; font-size: 0.78rem;">
                      <span style="min-width: 5rem;">{rij.label}</span>
                      <input type="range" min="0" max="2" step="0.01" value={mechGains[rij.i]}
                        on:input={(e) => zetMechGain(rij.i, e.currentTarget.value)}
                        on:dblclick={() => zetMechGain(rij.i, 1)}
                        style="flex: 1;" />
                      <span style="min-width: 3.5rem; text-align: right; opacity: 0.7;">{Math.round(mechGains[rij.i] * 100)}%</span>
                    </label>
                  {/if}
                {/each}
              {/if}
              {#if heeftBlower}
                <label style="display: flex; align-items: center; gap: 0.4rem; margin-top: 0.4rem; font-size: 0.78rem;">
                  <input type="checkbox" checked={motorAan} on:change={(e) => zetMotor(e.target.checked)} />
                  <span>{$t('background.motor_on')}</span>
                </label>
              {/if}
              {#if heeftToetsklikken}
                <label style="display: flex; align-items: center; gap: 0.4rem; margin-top: 0.4rem; font-size: 0.78rem;">
                  <input type="checkbox" checked={toetsmechaniekAan}
                    on:change={(e) => zetToetsmechaniek(e.target.checked)} />
                  <span>{$t('background.key_action')}</span>
                </label>
                {#if toetsmechHerladen}
                  <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--warning, #d9a441); line-height: 1.35;">{$t('background.key_action_reload')}</p>
                {/if}
              {/if}
            </div>
            {/if}

            <!-- Crescendo -->
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'crescendo' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-settings-crescendo">{$t('settings.crescendo')}</h3>
              <div style="display:flex; align-items:center; gap:0.5rem;">
                <label class="swell-toggle">
                  <input type="checkbox" checked={crescendoEnabled}
                    on:change={(e) => setCrescendoEnabledUI(e.target.checked)}
                  />
                  <span class="swell-toggle-label">{$t('settings.crescendo_enabled')}</span>
                </label>
                <button
                  class="btn btn-ghost btn-sm"
                  class:learning={globalLearningAction === ACTION_CRESCENDO_ENABLE}
                  on:click={() => learnGlobalAction(ACTION_CRESCENDO_ENABLE)}
                  disabled={globalLearningAction !== null && globalLearningAction !== ACTION_CRESCENDO_ENABLE}
                  title={$t('crescendo.learn_enable_title').replace('{n}', globalMidiBindings[ACTION_CRESCENDO_ENABLE] || 0)}
                  style="font-size:0.7rem; padding:0.2rem 0.5rem; border:1px solid {globalMidiBindings[ACTION_CRESCENDO_ENABLE] > 0 ? 'var(--midi-indicator)' : 'var(--accent-soft-2)'};"
                >
                  {#if globalLearningAction === ACTION_CRESCENDO_ENABLE}
                    <span class="learning-indicator"></span>{$t('midi.learning_wait')}
                  {:else}
                    {$t('midi.learn_short').replace('{count}', globalMidiBindings[ACTION_CRESCENDO_ENABLE] || 0).replace('{max}', 4)}
                  {/if}
                </button>
              </div>
              <!-- Dode-trede-waarschuwing: BUITEN het {#if crescendoEnabled}-blok,
                   want juist met de crescendo uit (of zonder gevulde trappen) is de
                   ingeleerde CC voor álles dood — ook als zwelkast — en verdwijnt
                   het hele crescendo-blok uit beeld. -->
              {#if crescendoBinding && !crescendoEnabled}
                <p class="pedal-warn">{$t('crescendo.binding_disabled_warn').replace('{channel}', crescendoBinding.channel + 1).replace('{cc}', crescendoBinding.cc)}</p>
              {:else if crescendoBinding && !(crescendoStages || []).some(st => Array.isArray(st) && st.length)}
                <p class="pedal-warn">{$t('crescendo.binding_empty_warn').replace('{channel}', crescendoBinding.channel + 1).replace('{cc}', crescendoBinding.cc)}</p>
              {/if}
              {#if pedalNotice && pedalNotice.scope === 'crescendo'}
                <p class="pedal-notice">{pedalNotice.text}</p>
              {/if}
              {#if crescendoEnabled}
                <div style="margin-top: 0.5rem;">
                  <div class="swell-config-row" style="margin-bottom: 0.5rem;">
                    <span class="swell-config-label">{$t('settings.crescendo_steps')}</span>
                    <select style="flex:1; font-size: 0.8rem;" value={crescendoNumStages} on:change={(e) => setCrescendoNumStagesUI(parseInt(e.target.value, 10) || 15)}>
                      {#each [8, 12, 15, 20, 24, 32] as n}
                        <option value={n}>{n}</option>
                      {/each}
                    </select>
                  </div>
                  <div style="display:flex; gap:0.4rem; margin-bottom: 0.5rem;">
                    <button class="btn btn-secondary btn-sm" style="flex:1;" on:click={autoFillCrescendo} title={$t('crescendo.autofill_title')}>
                      {$t('crescendo.autofill')}
                    </button>
                    {#if setCrescendoInfo}
                      <button class="btn btn-secondary btn-sm" style="flex:1;" on:click={autoFillCrescendoVanSet}
                        title={$t('crescendo.van_set_title').replace('{trappen}', setCrescendoInfo.trappen_voor_orgel).replace('{registers}', setCrescendoInfo.registers_volste_trap)}>
                        {$t('crescendo.van_set')}
                      </button>
                    {/if}
                    {#if crescVorige}
                      <button class="btn btn-ghost btn-sm" on:click={crescOngedaan} title={$t('crescendo.undo_title')}>
                        {$t('crescendo.undo')}
                      </button>
                    {/if}
                    <button class="btn btn-ghost btn-sm" on:click={clearCrescendo} title={$t('crescendo.clear_title')}>
                      {$t('settings.crescendo_clear')}
                    </button>
                  </div>
                  <!-- Opties voor Auto-fill (0.7.67), per orgel onthouden. -->
                  <div class="cresc-opties">
                    <label title={$t('crescendo.opt_couplers_title')}>
                      <input type="checkbox" checked={crescOpties.koppels} on:change={(e) => zetCrescOptie('koppels', e.target.checked)} />
                      {$t('crescendo.opt_couplers')}
                    </label>
                    <label title={$t('crescendo.opt_colour_title')}>
                      <input type="checkbox" checked={crescOpties.kleur} on:change={(e) => zetCrescOptie('kleur', e.target.checked)} />
                      {$t('crescendo.opt_colour')}
                    </label>
                    <label title={$t('crescendo.opt_tutti_title')}>
                      <input type="checkbox" checked={crescOpties.tutti_extra} on:change={(e) => zetCrescOptie('tutti_extra', e.target.checked)} />
                      {$t('crescendo.opt_tutti')}
                    </label>
                    <label title={$t('crescendo.opt_octave_title')}>
                      <input type="checkbox" checked={crescOpties.octaafkoppels} on:change={(e) => zetCrescOptie('octaafkoppels', e.target.checked)} />
                      {$t('crescendo.opt_octave')}
                    </label>
                  </div>
                  <!-- Stage indicator -->
                  <div class="crescendo-bar">
                    {#each Array(crescendoNumStages) as _, i}
                      <div
                        class="crescendo-step"
                        class:active={i < crescendoStage}
                        on:click={() => setCrescendoStage(i + 1 === crescendoStage ? 0 : i + 1)}
                        title={$t('crescendo.step_title').replace('{n}', i + 1).replace('{count}', crescendoStages[i] ? crescendoStages[i].length : 0)}
                      ></div>
                    {/each}
                  </div>
                  <div style="text-align: center; font-size: 0.7rem; color: var(--text-secondary); margin-top: 0.3rem;">
                    {$t('settings.crescendo_stage')} {crescendoStage} / {crescendoNumStages}
                    {#if crescendoStages[crescendoStage - 1]}
                      — {$t('library.stops_count').replace('{count}', crescendoStages[crescendoStage - 1].length)}
                    {/if}
                  </div>

                  <!-- Crescendo-editor: matrix (rijen = registers per divisie, kolommen = stappen).
                       Klik een cel = aan/uit. Shift+klik = cumulatief vanaf die stap t/m het einde. -->
                  {#if displayOrgan}
                    <div class="cresc-editor-hint">
                      {$t('crescendo.editor_hint_click')} · <strong>{$t('crescendo.shift_click')}</strong> {$t('crescendo.editor_hint_shift')}
                    </div>
                    <div class="cresc-table-wrap">
                      <table class="cresc-table">
                        <thead>
                          <tr>
                            <th class="cresc-corner">{$t('crescendo.corner_header')}</th>
                            {#each Array(crescendoNumStages) as _, s}
                              <th
                                class="cresc-step-h"
                                class:active={s + 1 === crescendoStage}
                                on:click={() => setCrescendoStage(s + 1 === crescendoStage ? 0 : s + 1)}
                                title={$t('crescendo.step_preview_title').replace('{n}', s + 1)}
                              >{s + 1}</th>
                            {/each}
                          </tr>
                        </thead>
                        <tbody>
                          {#if (organInfo?.couplers || []).length}
                            <tr class="cresc-div-row">
                              <td class="cresc-div-name" colspan={crescendoNumStages + 1}>{$t('couplers.title')}</td>
                            </tr>
                            {#each organInfo.couplers as koppel}
                              <tr>
                                <td class="cresc-stop-name" title="{koppel.name}">{koppel.name}</td>
                                {#each Array(crescendoNumStages) as _, s}
                                  <td class="cresc-cell" class:colactive={s + 1 === crescendoStage}>
                                    <button
                                      type="button"
                                      class="cresc-cell-btn"
                                      class:on={(crescendoStages[s] || []).includes(koppel.id)}
                                      on:click={(e) => { if (e.shiftKey) fillStopFrom(s, koppel.id); else toggleCrescCell(s, koppel.id); }}
                                      title={$t('crescendo.cell_title').replace('{n}', s + 1).replace('{name}', koppel.name)}
                                      aria-label={$t('crescendo.cell_label').replace('{n}', s + 1).replace('{name}', koppel.name)}
                                    >{(crescendoStages[s] || []).includes(koppel.id) ? '●' : ''}</button>
                                  </td>
                                {/each}
                              </tr>
                            {/each}
                          {/if}
                          {#each displayOrgan.divisions as div}
                            <tr class="cresc-div-row">
                              <td class="cresc-div-name" colspan={crescendoNumStages + 1}>{div.display_name || div.name}</td>
                            </tr>
                            {#each div.stops as stop}
                              <tr>
                                <td class="cresc-stop-name" title="{stop.name}{stop.regel ? ' ' + stop.regel : ''}">
                                  {stop.name}{stop.regel ? ' ' + stop.regel : ''}
                                </td>
                                {#each Array(crescendoNumStages) as _, s}
                                  <td class="cresc-cell" class:colactive={s + 1 === crescendoStage}>
                                    <button
                                      type="button"
                                      class="cresc-cell-btn"
                                      class:on={(crescendoStages[s] || []).includes(stop.id)}
                                      on:click={(e) => { if (e.shiftKey) fillStopFrom(s, stop.id); else toggleCrescCell(s, stop.id); }}
                                      title={$t('crescendo.cell_title').replace('{n}', s + 1).replace('{name}', stop.name)}
                                      aria-label={$t('crescendo.cell_label').replace('{n}', s + 1).replace('{name}', stop.name)}
                                    >{(crescendoStages[s] || []).includes(stop.id) ? '●' : ''}</button>
                                  </td>
                                {/each}
                              </tr>
                            {/each}
                          {/each}
                        </tbody>
                      </table>
                    </div>
                  {/if}

                  <!-- MIDI Learn -->
                  <button class="btn btn-secondary midi-learn-btn" style="width: 100%; margin-top: 0.5rem;"
                    class:learning={crescendoLearning}
                    on:click={learnCrescendoPedal}
                    disabled={crescendoLearning || learningSwellDivision !== null}
                  >
                    {#if crescendoLearning}
                      <span class="learning-indicator"></span> {$t('settings.crescendo_learning')}
                    {:else if crescendoBinding}
                      {$t('crescendo.pedal_cc').replace('{cc}', crescendoBinding.cc)}
                    {:else}
                      {$t('settings.crescendo_learn')}
                    {/if}
                  </button>
                  <!-- Handmatig: kanaal + CC direct invullen (alternatief voor inleren) -->
                  <div class="swell-config-row" style="margin-top:0.3rem;" title={$t('crescendo.manual_title')}>
                    <span class="swell-config-label">{$t('crescendo.manual')}</span>
                    <select
                      value={crescendoBinding ? crescendoBinding.channel + 1 : ''}
                      on:change={(e) => { if (e.target.value !== '') setCrescendoManualUI(parseInt(e.target.value), crescendoBinding ? crescendoBinding.cc : null); }}
                      title={$t('crescendo.midi_channel_title')}
                    >
                      <option value="" disabled>{$t('crescendo.channel_abbr')}</option>
                      {#each Array(16).fill().map((_, i) => i + 1) as ch}
                        <option value={ch}>{ch}</option>
                      {/each}
                    </select>
                    <input type="number" min="0" max="127" class="pedal-range-input"
                      value={crescendoBinding?.cc ?? ''}
                      placeholder="CC"
                      on:change={(e) => setCrescendoManualUI((crescendoBinding?.channel ?? 0) + 1, e.target.value === '' ? null : parseInt(e.target.value))}
                      title={$t('crescendo.cc_number_title')}
                    />
                    {#if crescendoBinding}
                      <button class="btn btn-ghost btn-sm swell-clear-btn" on:click={clearCrescendoBindingUI} title={$t('crescendo.clear_binding_title')}>&#x2715;</button>
                    {/if}
                  </div>
                  {#if crescendoBinding}
                    <label class="swell-toggle" style="margin-top: 0.4rem; width: 100%;" title={$t('crescendo.invert_title')}>
                      <input
                        type="checkbox"
                        checked={crescendoBinding.invert === true}
                        on:change={(e) => toggleCrescendoInvert(e.target.checked)}
                      />
                      <span>{$t('crescendo.invert')}</span>
                    </label>
                    <div class="swell-config-row" style="margin-top:0.3rem;" title={$t('crescendo.range_title')}>
                      <span class="swell-config-label">{$t('crescendo.range')}</span>
                      <input type="number" min="0" max="127" class="pedal-range-input"
                        value={crescendoBinding.min}
                        on:change={(e) => setCrescendoRangeUI(parseInt(e.target.value), crescendoBinding.max)}
                        title={$t('crescendo.range_min')}
                      />
                      <span style="color:var(--text-muted);">–</span>
                      <input type="number" min="0" max="127" class="pedal-range-input"
                        value={crescendoBinding.max}
                        on:change={(e) => setCrescendoRangeUI(crescendoBinding.min, parseInt(e.target.value))}
                        title={$t('crescendo.range_max')}
                      />
                    </div>
                    <!-- Live volgbalk: toont de actuele crescendo-trap terwijl je het pedaal beweegt. -->
                    <div class="swell-config-row" style="margin-top:0.3rem;" title={$t('crescendo.live_title')}>
                      <span class="swell-config-label">{$t('crescendo.live')}</span>
                      <div class="follow-bar">
                        <div class="follow-bar-fill" style="width: {crescLiveTotal > 0 ? Math.round((crescLiveStage / crescLiveTotal) * 100) : 0}%"></div>
                      </div>
                      <span class="swell-config-value">{crescLiveStage}/{crescLiveTotal}</span>
                    </div>
                  {/if}
                </div>
              {/if}
            </div>

            <!-- Register Sortering -->
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'weergave' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-settings-register_sort">{$t('settings.register_sort')}</h3>
              {#if displayOrgan}
                {#each displayOrgan.divisions as division}
                  <div class="sort-division">
                    <div class="sort-division-header">
                      <span class="sort-division-name">{division.display_name || division.name}</span>
                      <div class="sort-presets">
                        <button class="btn btn-ghost btn-xs" on:click={() => sortByPitch(division.name, (organInfo || demoOrgan).divisions.find(d => d.name === division.name)?.stops || [])}>{$t('sorting.by_pitch')}</button>
                        <button class="btn btn-ghost btn-xs" on:click={() => sortByFamily(division.name, (organInfo || demoOrgan).divisions.find(d => d.name === division.name)?.stops || [])}>{$t('sorting.by_family')}</button>
                        <button class="btn btn-ghost btn-xs" title={$t('sorting.original_title')} on:click={() => resetOrder(division.name)}>{$t('sorting.original')}</button>
                      </div>
                    </div>
                    <div class="sort-list">
                      {#each division.stops as stop, idx}
                        <div
                          class="sort-row"
                          class:drag-over={!!(sortDrag && sortDrag.active && sortDrag.div === division.name && sortDrag.overIdx === idx && sortDrag.fromIdx !== idx)}
                          class:dragging={!!(sortDrag && sortDrag.active && sortDrag.div === division.name && sortDrag.fromIdx === idx)}
                          data-sort-div={division.name}
                          data-sort-idx={idx}
                          on:pointerdown={(e) => sortPointerDown(e, division.name, idx)}
                        >
                          <span class="sort-handle">&#x2630;</span>
                          <span class="sort-color familie-{stop.familie || 'principaal'} groep-{stopGroupOverride[stop.id] || stop.groep || 'grond'}"></span>
                          <span class="sort-name">{stop.name}</span>
                          <span class="sort-pitch">{stop.regel || ''}</span>
                          <select class="sort-group-select" title={$t('sorting.group_title')}
                            on:pointerdown|stopPropagation
                            on:change|stopPropagation={(e) => setStopGroup(stop.id, e.target.value)}>
                            <option value="auto" selected={!stopGroupOverride[stop.id]}>{$t('sorting.group_auto')}</option>
                            <option value="grond" selected={stopGroupOverride[stop.id] === 'grond'}>{$t('sorting.group_foundation')}</option>
                            <option value="vul" selected={stopGroupOverride[stop.id] === 'vul'}>{$t('sorting.group_mutation')}</option>
                            <option value="tong" selected={stopGroupOverride[stop.id] === 'tong'}>{$t('sorting.group_reed')}</option>
                          </select>
                          <button class="btn btn-ghost btn-xs" title={$t('sorting.move_up')} disabled={idx === 0}
                            on:click|stopPropagation={() => moveStop(division.name, idx, -1)}>▲</button>
                          <button class="btn btn-ghost btn-xs" title={$t('sorting.move_down')} disabled={idx === division.stops.length - 1}
                            on:click|stopPropagation={() => moveStop(division.name, idx, 1)}>▼</button>
                        </div>
                      {/each}
                      {#each koppelsVanGroep(displayOrgan.couplers, visibleCouplers, division.name, couplerPlacement, stopOrder) as coupler, idx (coupler.id)}
                        {@const groep = koppelSleutel(division.name)}
                        <div
                          class="sort-row"
                          class:drag-over={!!(sortDrag && sortDrag.active && sortDrag.div === groep && sortDrag.overIdx === idx && sortDrag.fromIdx !== idx)}
                          class:dragging={!!(sortDrag && sortDrag.active && sortDrag.div === groep && sortDrag.fromIdx === idx)}
                          data-sort-div={groep}
                          data-sort-idx={idx}
                          on:pointerdown={(e) => sortPointerDown(e, groep, idx)}
                        >
                          <span class="sort-handle">&#x2630;</span>
                          <span class="sort-name">{couplerLabel(coupler)}</span>
                          <span class="sort-pitch">{$t('couplers.title')}</span>
                          <button class="btn btn-ghost btn-xs" title={$t('sorting.move_up')} disabled={idx === 0}
                            on:click|stopPropagation={() => moveStop(groep, idx, -1)}>▲</button>
                          <button class="btn btn-ghost btn-xs" title={$t('sorting.move_down')}
                            disabled={idx === koppelsVanGroep(displayOrgan.couplers, visibleCouplers, division.name, couplerPlacement, stopOrder).length - 1}
                            on:click|stopPropagation={() => moveStop(groep, idx, 1)}>▼</button>
                        </div>
                      {/each}
                    </div>
                  </div>
                {/each}
              {/if}
            </div>

            <!-- Instellingen Export/Import -->
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'weergave' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title">{$t('settings.export_import')}</h3>
              <div style="display: flex; flex-direction: column; gap: 0.4rem;">
                <button class="btn btn-secondary btn-sm" on:click={exportSettings}>
                  {$t('settings.export_settings')}
                </button>
                <button class="btn btn-secondary btn-sm" on:click={importSettings}>
                  {$t('settings.import_settings')}
                </button>
                {#if !secondary}
                  <button class="btn btn-secondary btn-sm" on:click={() => dispatch('restoreLegacySettings')}>
                    {$t('settings.legacy_import_button')}
                  </button>
                {/if}
              </div>
              <p style="font-size: 0.7rem; color: var(--text-secondary); margin-top: 0.4rem;">
                {$t('settings.autosave_hint')}
              </p>
            </div>
          </div>

          <!-- Kolom 2: MIDI Mapping + Layout -->
          <div class="instellingen-section">
            <div class="midi-mapping-container" class:inst-verborgen={instTabOrgel !== 'midi' && instTabOrgel !== 'alles'}>
              <div class="midi-mapping-header">
                <h3 id="sec-settings-midi_mapping_title">{$t('settings.midi_mapping_title')}</h3>
                <button class="btn btn-ghost btn-sm" style="margin-left:auto;" on:click={wizardStart} title={$t('wizard.reopen_title')}>{$t('wizard.reopen')}</button>
                <p>{$t('learn.hint_press_first')} <strong>{$t('learn.hint_lowest_key')}</strong>{$t('learn.hint_then')} <strong>{$t('learn.hint_highest_key')}</strong>.</p>
              </div>

              {#if audioChannelCount >= 2}
                <div class="ccis-global" title={$t('ccis.global_title')}>
                  <div style="display:flex; align-items:center; gap:0.5rem; margin-bottom:0.4rem;">
                    <strong style="color: var(--text);">{$t('ccis.global_label')}</strong>
                    <span style="font-size:0.72rem; color:var(--text-muted);">{$t('ccis.global_desc')}</span>
                  </div>
                  <div class="swell-config-sliders">
                    <div class="swell-config-row" title={$t('ccis.strength_title')}>
                      <span class="swell-config-label">{$t('ccis.strength')}</span>
                      <input type="range" min="0" max="100" step="5" bind:value={ccisStrength} on:change={applyCcisSpread} />
                      <span class="swell-config-value">{ccisStrength}%</span>
                    </div>
                    <div class="swell-config-row" title={$t('ccis.falloff_title')}>
                      <span class="swell-config-label">{$t('ccis.falloff')}</span>
                      <input type="range" min="0" max="100" step="5" bind:value={ccisFalloff} on:change={applyCcisSpread} />
                      <span class="swell-config-value">{ccisFalloff}%</span>
                    </div>
                    <div class="swell-config-row" title={$t('ccis.swap_title')}>
                      <span class="swell-config-label">{$t('ccis.sides')}</span>
                      <label class="swell-toggle" style="flex:1;">
                        <input type="checkbox" bind:checked={ccisSwap} on:change={applyCcisSpread} />
                        <span>{$t('ccis.swap_label')}</span>
                      </label>
                    </div>
                  </div>
                </div>
              {/if}

              {#each displayOrgan.divisions as division, divIdx}
                {@const m = midiMapByDiv[division.name]}
                <!-- Effectregisters zijn geen klavier: hun uitgangen staan bij
                     "Audio-uitgang bijgeluiden" (0.8.92). -->
                {#if !division.__toy_division}
                <div class="midi-mapping-row">
                  <div class="midi-mapping-division">
                    <span class="division-label">{division.display_name || division.name}</span>
                    {#if m && m.first_midi_note != null && m.last_midi_note != null}
                      <span class="division-range">({midiToNoteName(m.first_midi_note)} - {midiToNoteName(m.last_midi_note)})</span>
                    {/if}
                  </div>

                  <div class="midi-mapping-controls">
                    <div class="midi-channel-select">
                      <label for="channel-{division.name}">{$t('settings.midi_channel')}:</label>
                      <!-- Weergave is 1-16 (zoals op MIDI-apparatuur); intern/op de
                           kabel is het kanaal 0-15. De oude versie stuurde de
                           1-16-waarde ongecorrigeerd door, waardoor handmatig
                           "kanaal 1" op wire-kanaal 1 (= apparaat-kanaal 2)
                           filterde en het klavier zweeg; geleerde kanalen (0-15)
                           pasten bovendien bij geen enkele optie → lege dropdown. -->
                      <select
                        id="channel-{division.name}"
                        value={(m?.channel != null) ? m.channel + 1 : ''}
                        on:change={(e) => setMidiChannel(division.name, e.target.value === '' ? null : parseInt(e.target.value) - 1)}
                      >
                        <option value="">{$t('settings.midi_all_channels')}</option>
                        {#each Array(16).fill().map((_, i) => i + 1) as ch}
                          <option value={ch}>{ch}</option>
                        {/each}
                      </select>
                    </div>

                    <button
                      class="btn btn-secondary midi-learn-btn"
                      class:learning={learningDivision === division.name}
                      on:click={() => learnChannel(division.name)}
                      disabled={learningDivision !== null && learningDivision !== division.name}
                    >
                      {#if learningDivision === division.name}
                        <span class="learning-indicator"></span>
                        {#if learningStep === 1}
                          {$t('learn.lowest_key_wait')}
                        {:else if learningStep === 2}
                          {$t('learn.highest_key_wait')}
                        {:else}
                          {$t('learn.learning')}
                        {/if}
                      {:else}
                        {$t('learn.learn')}
                      {/if}
                    </button>

                    <div class="midi-transpose">
                      <label for="transpose-{division.name}">{$t('settings.midi_transpose_abbr')}:</label>
                      <input
                        id="transpose-{division.name}"
                        type="number"
                        min="-24"
                        max="24"
                        value={m?.transpose ?? 0}
                        on:change={(e) => setTranspose(division.name, parseInt(e.target.value) || 0)}
                      />
                    </div>

                    <!-- Handmatig toetsenbereik (alternatief voor 'Leer'): laagste
                         en hoogste MIDI-noot van dit klavier, direct in te typen. -->
                    <div class="midi-transpose" title={$t('settings.midi_key_range_title')}>
                      <label for="range-lo-{division.name}">{$t('settings.midi_key_range')}:</label>
                      <input
                        id="range-lo-{division.name}"
                        type="number" min="0" max="127" placeholder={$t('settings.midi_key_range_low')}
                        value={m?.first_midi_note ?? ''}
                        on:change={(e) => setKeyRangeUI(division.name, e.target.value === '' ? null : parseInt(e.target.value), m?.last_midi_note ?? null)}
                        title="{$t('settings.midi_lowest_note_title')} {m?.first_midi_note != null ? `(${midiToNoteName(m.first_midi_note)})` : ''}"
                      />
                      <input
                        type="number" min="0" max="127" placeholder={$t('settings.midi_key_range_high')}
                        value={m?.last_midi_note ?? ''}
                        on:change={(e) => setKeyRangeUI(division.name, m?.first_midi_note ?? null, e.target.value === '' ? null : parseInt(e.target.value))}
                        title="{$t('settings.midi_highest_note_title')} {m?.last_midi_note != null ? `(${midiToNoteName(m.last_midi_note)})` : ''}"
                      />
                    </div>

                    <!-- Kort octaaf (C/E): historische klaviatuur waarvan de
                         onderste octaaf niet volledig is. Werkt alleen met een
                         ingeleerde laagste toets, dus dat staat erbij. -->
                    <label class="swell-toggle" title={$t('settings.short_octave_title')}>
                      <input
                        type="checkbox"
                        checked={m?.short_octave === true}
                        disabled={m?.first_midi_note == null}
                        on:change={(e) => setShortOctave(division.name, e.target.checked)}
                      />
                      <span class="swell-toggle-label">{$t('settings.short_octave')}</span>
                    </label>
                    {#if m?.short_octave && m?.first_midi_note == null}
                      <p class="settings-hint" style="margin:0;">{$t('settings.short_octave_needs_range')}</p>
                    {/if}

                    <label class="swell-toggle" title={$t('swell.toggle_title')}>
                      <input
                        type="checkbox"
                        checked={isSwellEnabled(division.name, swellEnabled)}
                        on:change={() => toggleSwellEnabled(division.name)}
                      />
                      <span class="swell-toggle-label">{$t('settings.swell_box')}</span>
                    </label>
                    {#if isSwellEnabled(division.name, swellEnabled)}
                      <button
                        class="btn btn-secondary midi-learn-btn swell-learn-btn"
                        class:learning={learningSwellDivision === division.name}
                        on:click={() => learnSwellPedal(division.name)}
                        disabled={learningSwellDivision !== null || crescendoLearning}
                      >
                        {#if learningSwellDivision === division.name}
                          <span class="learning-indicator"></span>
                          {$t('settings.midi_swell_learning')}
                        {:else if swellBindings[division.name]}
                          CC{swellBindings[division.name].cc_num}
                        {:else}
                          {$t('settings.midi_swell_learn')}
                        {/if}
                      </button>
                      <!-- Handmatig: kanaal + CC direct invullen (alternatief voor inleren) -->
                      <div class="swell-config-row" title={$t('swell.manual_title')}>
                        <span class="swell-config-label">{$t('swell.manual')}</span>
                        <select
                          value={swellBindings[division.name] ? swellBindings[division.name].channel + 1 : ''}
                          on:change={(e) => { if (e.target.value !== '') setSwellManualUI(division.name, divIdx, parseInt(e.target.value), swellBindings[division.name] ? swellBindings[division.name].cc_num : null); }}
                          title={$t('swell.midi_channel_title')}
                        >
                          <option value="" disabled>{$t('swell.channel_abbr')}</option>
                          {#each Array(16).fill().map((_, i) => i + 1) as ch}
                            <option value={ch}>{ch}</option>
                          {/each}
                        </select>
                        <input type="number" min="0" max="127" class="pedal-range-input"
                          value={swellBindings[division.name]?.cc_num ?? ''}
                          placeholder="CC"
                          on:change={(e) => setSwellManualUI(division.name, divIdx, (swellBindings[division.name]?.channel ?? 0) + 1, e.target.value === '' ? null : parseInt(e.target.value))}
                          title={$t('swell.cc_number_title')}
                        />
                      </div>
                      {#if pedalNotice && pedalNotice.scope === division.name}
                        <p class="pedal-notice">{pedalNotice.text}</p>
                      {/if}
                      {#if swellBindings[division.name]}
                        <button
                          class="btn btn-ghost btn-sm swell-clear-btn"
                          on:click={() => clearSwellBinding(division.name)}
                          title={$t('swell.clear_binding_title')}
                        >&#x2715;</button>
                        <label class="swell-toggle" title={$t('swell.invert_title')}>
                          <input
                            type="checkbox"
                            checked={swellBindings[division.name].invert === true}
                            on:change={(e) => toggleSwellInvert(division.name, e.target.checked)}
                          />
                          <span>{$t('swell.invert')}</span>
                        </label>
                        <div class="swell-config-row" title={$t('swell.range_title')}>
                          <span class="swell-config-label">{$t('swell.range')}</span>
                          <input type="number" min="0" max="127" class="pedal-range-input"
                            value={swellBindings[division.name].min_val}
                            on:change={(e) => setSwellRangeUI(division.name, parseInt(e.target.value), swellBindings[division.name].max_val)}
                            title={$t('swell.range_min')}
                          />
                          <span style="color:var(--text-muted);">–</span>
                          <input type="number" min="0" max="127" class="pedal-range-input"
                            value={swellBindings[division.name].max_val}
                            on:change={(e) => setSwellRangeUI(division.name, swellBindings[division.name].min_val, parseInt(e.target.value))}
                            title={$t('swell.range_max')}
                          />
                        </div>
                        <!-- Live volgbalk: toont de actuele zwelstand terwijl je het pedaal beweegt. -->
                        <div class="swell-config-row" title={$t('swell.live_title')}>
                          <span class="swell-config-label">{$t('swell.live')}</span>
                          <div class="follow-bar">
                            <div class="follow-bar-fill" style="width: {Math.round((divisionVolumes[division.name] ?? 1.0) * 100)}%"></div>
                          </div>
                          <span class="swell-config-value">{Math.round((divisionVolumes[division.name] ?? 1.0) * 100)}%</span>
                        </div>
                      {/if}
                      <div class="swell-config-sliders">
                        <div class="swell-config-row">
                          <span class="swell-config-label">{$t('swell.min_volume')}</span>
                          <input type="range" min="-30" max="-5" step="1"
                            value={getSwellMinDb(division.name, swellMinDb)}
                            on:input={(e) => { swellMinDb[division.name] = parseInt(e.target.value); swellMinDb = swellMinDb; updateSwellConfig(division.name); }}
                          />
                          <span class="swell-config-value">{getSwellMinDb(division.name, swellMinDb)} dB</span>
                        </div>
                        <div class="swell-config-row">
                          <span class="swell-config-label">{$t('swell.filter_closed')}</span>
                          <input type="range" min="200" max="5000" step="50"
                            value={getSwellFilterCutoff(division.name, swellFilterCutoff)}
                            on:input={(e) => { swellFilterCutoff[division.name] = parseInt(e.target.value); swellFilterCutoff = swellFilterCutoff; updateSwellConfig(division.name); }}
                          />
                          <span class="swell-config-value">{getSwellFilterCutoff(division.name, swellFilterCutoff)} Hz</span>
                        </div>
                      </div>
                    {/if}

                    <!-- Wind-groep keuze (per-groep config zit in aparte sectie boven) -->
                    <div style="display:flex; align-items:center; gap:0.6rem; margin-top:0.3rem; flex-wrap:wrap;">
                      <label style="display:flex; align-items:center; gap:0.35rem; font-size:0.78rem; color:var(--text-secondary);">
                        <span title={$t('wind.group_title')}>{$t('settings.windvoorziening')}</span>
                        <select
                          value={windGroepPerDivisie[divIdx] ?? 0}
                          on:change={(e) => onWindGroupChange(division.name, e.target.value)}
                          style="padding:0.25rem 0.5rem; background:var(--bg-elevated); border:1px solid var(--accent-soft-2); border-radius:var(--radius-sm); color:var(--text); font-size:0.78rem;"
                          title={$t('wind.group_select_title')}
                        >
                          {#each Array(Math.max(1, Math.min(numWindGroups, 8))) as _, gIdx}
                            <option value={gIdx}>{$t('settings.wind_group')} {gIdx + 1}</option>
                          {/each}
                        </select>
                      </label>
                    </div>

                    <!-- Stereo Pan -->
                    <div class="swell-config-sliders" style="margin-top: 0.3rem;">
                      <div class="swell-config-row">
                        <span class="swell-config-label">{$t('settings.pan')}</span>
                        <input type="range" min="-100" max="100" step="5"
                          value={getDivisionPan(division.name, divisionPans)}
                          on:input={(e) => onPanChange(division.name, parseInt(e.target.value))}
                        />
                        <span class="swell-config-value">{formatPan(getDivisionPan(division.name, divisionPans), $t)}</span>
                      </div>
                      {#if audioChannelCount >= 2}
                        {@const divChannels = Array.isArray(divisionOutputChannels[division.name]) ? divisionOutputChannels[division.name] : []}
                        {@const allOut = divChannels.length > 0 && divChannels.every(c => c >= audioChannelCount)}
                        {@const partOut = !allOut && divChannels.some(c => c >= audioChannelCount)}
                        <div class="swell-config-row" title={$t('settings.channels_per_division_hint').replace('{host}', audioHostActual || '?')}>
                          <span class="swell-config-label">{$t('settings.channels_per_division')}</span>
                          <div style="display:flex; flex-wrap:wrap; gap:0.25rem; flex:1;">
                            {#each Array(audioChannelCount) as _, ch}
                              {@const isOn = divChannels.includes(ch)}
                              <label class="ch-chip" class:on={isOn} title="{channelLabel(ch, audioChannelCount)}">
                                <input type="checkbox" checked={isOn} disabled={routingWritePending || audioProfileSwitching} on:change={() => toggleDivisionChannel(division.name, ch)} />
                                <span>{ch + 1}</span>
                              </label>
                            {/each}
                          </div>
                          <span class="swell-config-value">{audioChannelCount}ch</span>
                        </div>
                        {#if allOut || partOut}
                          <div class="swell-config-row">
                            <span class="swell-config-label"></span>
                            <span class="swell-config-value" style="color: var(--warning, #d9a441); flex:1; text-align:left;" title={$t('settings.channel_out_of_range_hint')}>
                              {allOut
                                ? $t('settings.channel_out_of_range')
                                : $t('settings.channel_partly_out_of_range').replace('{list}', divChannels.filter(c => c >= audioChannelCount).map(c => c + 1).join(', '))}
                            </span>
                          </div>
                        {/if}
                        <div class="swell-config-row" title={$t('ccis.division_title')}>
                          <span class="swell-config-label">{$t('ccis.short_label')}</span>
                          <label class="swell-toggle" style="flex:1;">
                            <input type="checkbox" checked={getDivisionCcis(division.name, divisionCcis)} on:change={() => toggleDivisionCcis(division.name)} />
                            <span>{$t('ccis.enable_on_division')}</span>
                          </label>
                        </div>
                      {/if}
                    </div>

                    <!-- Waar komt de tremulant van deze divisie vandaan? Zonder
                         dit regeltje bleef "waarom hoor ik de nagebootste?" een
                         raadsel: bij de meeste GrandOrgue-sets staat er domweg
                         geen tremulant-opname in de set. -->
                    {#if division.has_tremulant}
                      <p class="settings-hint" style="margin:0.35rem 0 0;">
                        {#if division.tremulant_kind === 'wave' || division.tremulant_kind === 'samples'}
                          {$t('settings.tremulant_from_samples')}
                        {:else}
                          {$t('settings.tremulant_simulated')}
                        {/if}
                      </p>
                    {/if}

                    <!-- Tremulant LFO + MIDI learn knopje -->
                    <div style="display:flex; align-items:center; gap:0.5rem; margin-top:0.3rem;">
                      <label class="swell-toggle" title={$t('settings.tremulant_enable_title')}>
                        <input
                          type="checkbox"
                          checked={tremLfoEnabled[division.name] === true}
                          on:change={() => setTremEnabled(division, tremLfoEnabled[division.name] !== true)}
                        />
                        <span class="swell-toggle-label">{$t('settings.tremulant_lfo')}</span>
                      </label>
                      <button
                        class="btn btn-ghost btn-sm"
                        class:learning={learningTremDivIdx === divIdx}
                        on:click={() => learnTremulantLfo(divIdx)}
                        disabled={learningTremDivIdx !== null && learningTremDivIdx !== divIdx}
                        title={$t('settings.tremulant_learn_title').replace('{n}', tremLfoMidiBindings[ACTION_TREM_LFO_BASE + divIdx] || 0)}
                        style="font-size:0.7rem; padding:0.2rem 0.5rem; border:1px solid {tremLfoMidiBindings[ACTION_TREM_LFO_BASE + divIdx] > 0 ? 'var(--midi-indicator)' : 'var(--accent-soft-2)'};"
                      >
                        {#if learningTremDivIdx === divIdx}
                          <span class="learning-indicator"></span>{$t('midi.learning_wait')}
                        {:else}
                          {$t('midi.learn_short').replace('{count}', tremLfoMidiBindings[ACTION_TREM_LFO_BASE + divIdx] || 0).replace('{max}', 4)}
                        {/if}
                      </button>
                    </div>
                    {#if tremLfoEnabled[division.name]}
                      <div class="swell-config-sliders">
                        <div class="swell-config-row">
                          <span class="swell-config-label">{$t('settings.tremulant_rate')}</span>
                          <input type="range" min="30" max="100" step="5"
                            value={(tremLfoRate[division.name] ?? 6.0) * 10}
                            on:input={(e) => { tremLfoRate[division.name] = parseInt(e.target.value) / 10; tremLfoRate = tremLfoRate; updateTremLfoParams(division.name); }}
                          />
                          <span class="swell-config-value">{(tremLfoRate[division.name] ?? 6.0).toFixed(1)} Hz</span>
                        </div>
                        <div class="swell-config-row">
                          <span class="swell-config-label">{$t('settings.tremulant_amp_depth')}</span>
                          <input type="range" min="1" max="25" step="1"
                            value={tremLfoAmpDepth[division.name] ?? 10}
                            on:input={(e) => { tremLfoAmpDepth[division.name] = parseInt(e.target.value); tremLfoAmpDepth = tremLfoAmpDepth; updateTremLfoParams(division.name); }}
                          />
                          <span class="swell-config-value">{tremLfoAmpDepth[division.name] ?? 10}%</span>
                        </div>
                        <div class="swell-config-row">
                          <span class="swell-config-label">{$t('settings.tremulant_pitch_depth')}</span>
                          <input type="range" min="5" max="40" step="1"
                            value={tremLfoPitchDepth[division.name] ?? 15}
                            on:input={(e) => { tremLfoPitchDepth[division.name] = parseInt(e.target.value); tremLfoPitchDepth = tremLfoPitchDepth; updateTremLfoParams(division.name); }}
                          />
                          <span class="swell-config-value">{tremLfoPitchDepth[division.name] ?? 15} ct</span>
                        </div>
                      </div>
                    {/if}
                  </div>
                </div>
                {/if}
              {/each}

              <!-- Audio-uitgangen per bijgeluid-soort (0.8.82). Alleen rijen
                   voor soorten die in de set voorkomen. Zonder keuze = kanalen
                   1-2 (front L/R), net als vroeger. -->
              {#if audioChannelCount >= 2 && (heeftBlower || heeftAmbient || heeftToys || heeftTremulantNoise)}
                <div class="midi-mapping-header" style="margin-top: 1.5rem;">
                  <h3>{$t('settings.background_channels_title')}</h3>
                </div>
                <p class="settings-hint" style="margin: 0 0 0.4rem;">{$t('settings.background_channels_hint')}</p>
                {#each [
                  { kind: 0, show: heeftBlower, label: $t('settings.background_channels_blower') },
                  { kind: 1, show: heeftAmbient || (organInfo?.key_click_count || 0) > 0 || heeftRegisterKlikken, label: $t('settings.background_channels_ambient') },
                  { kind: 2, show: heeftToys, label: $t('settings.background_channels_toys') },
                  { kind: 3, show: heeftTremulantNoise, label: $t('settings.background_channels_tremnoise') },
                ].filter(r => r.show) as row (row.kind)}
                  <div class="swell-config-row">
                    <span class="swell-config-label">{row.label}</span>
                    <div style="display:flex; flex-wrap:wrap; gap:0.25rem; flex:1;">
                      {#each Array(audioChannelCount) as _, ch}
                        {@const on = (backgroundChannels[row.kind] || [0, 1]).includes(ch)}
                        <label class="ch-chip" class:on title="{channelLabel(ch, audioChannelCount)}">
                          <input type="checkbox" checked={on} on:change={() => toggleBgChannel(row.kind, ch)} />
                          <span>{ch + 1}</span>
                        </label>
                      {/each}
                    </div>
                    <span class="swell-config-value">{audioChannelCount}ch</span>
                  </div>
                {/each}
              {/if}

              <!-- Doorlopend klavier -->
              <label class="swell-toggle" style="margin-top:1rem;" title={$t('settings.continuous_keyboard_title')}>
                <input type="checkbox" checked={doorlopendKlavier}
                  on:change={(e) => zetDoorlopendKlavier(e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.continuous_keyboard')}</span>
              </label>

              <!-- Automatisch bijstemmen (0.8.85): elke pijp op zijn
                   gelijkzwevende target brengen via de retune-tabel, los van
                   het temperament. Standaard aan — zonder dit klinken sets
                   zonder expliciete pitch-info in de ODF (Landau-demo e.d.)
                   vals, want ze gaan dan op bestandstoon. Uitzetten voor
                   bewuste "Origineel-stemming". -->
              <label class="swell-toggle" style="margin-top:0.75rem;" title={$t('settings.auto_retune_title')}>
                <input type="checkbox" checked={autoRetune}
                  on:change={(e) => zetAutoRetune(e.target.checked)} />
                <span class="swell-toggle-label">{$t('settings.auto_retune')}</span>
              </label>

              <!-- Toonhoogte-correctie (0.8.84): globale cents-offset. Voor
                   samplesets met een afwijkende base-pitch die niet uit de
                   ODF komt (bv. Landau-demo). Nul = geen correctie. -->
              <div class="swell-config-row" style="margin-top:0.75rem;" title={$t('settings.pitch_offset_title')}>
                <span class="swell-config-label">{$t('settings.pitch_offset')}</span>
                <input
                  type="range" min="-100" max="100" step="1"
                  value={pitchOffsetCents}
                  on:input={(e) => zetPitchOffset(e.target.value)}
                  style="flex:1;"
                />
                <span class="swell-config-value" style="min-width:4.5rem; text-align:right;">
                  {pitchOffsetCents > 0 ? '+' : ''}{pitchOffsetCents} ct
                </span>
                <button class="btn btn-ghost btn-xs" style="margin-left:0.4rem;"
                        on:click={() => zetPitchOffset(0)}
                        title={$t('settings.pitch_offset_reset_title')}>
                  {$t('settings.pitch_offset_reset')}
                </button>
              </div>


              <!-- Koppels -->
              {#if displayOrgan.couplers && displayOrgan.couplers.length > 0}
                <div class="midi-mapping-header" style="margin-top: 1.5rem;">
                  <h3>{$t('couplers.title')}</h3>
                </div>
                {#each displayOrgan.couplers as coupler}
                  <div class="midi-mapping-row coupler-mapping-row">
                    <div class="midi-mapping-division">
                      <label class="coupler-check">
                        <input
                          type="checkbox"
                          checked={isCouplerVisible(coupler.id, visibleCouplers)}
                          on:change={() => toggleCouplerVisibility(coupler.id)}
                        />
                        <span class="division-label">{coupler.name.replace(/\n/g, ' ')}</span>
                      </label>
                    </div>
                    <div class="midi-mapping-controls">
                      <button
                        class="btn btn-secondary midi-learn-btn swell-learn-btn"
                        on:click={() => learnCouplerMidi(coupler.midi_action_code)}
                      >
                        {$t('midi.learn_short').replace('{count}', couplerMidiBindings[coupler.midi_action_code] || 0).replace('{max}', 4)}
                      </button>
                      {#if couplerMidiBindings[coupler.midi_action_code] > 0}
                        <button
                          class="btn btn-ghost btn-sm swell-clear-btn"
                          on:click={() => clearCouplerMidi(coupler.midi_action_code)}
                          title={$t('midi.learn_clear')}
                        >&#x2715;</button>
                      {/if}
                    </div>
                  </div>
                {/each}
              {/if}

              <!-- Koppels die deze sampleset niet meebrengt maar die wel uit de
                   klavierindeling volgen: sub, super, melodie, bas, tongwerken af. -->
              {#if extraKoppelOpties.length > 0}
                <div class="midi-mapping-header" style="margin-top: 1.2rem;">
                  <h3>{$t('couplers.extra_title')}</h3>
                </div>
                <p class="settings-hint" style="margin: 0 0 0.4rem;">{$t('couplers.extra_hint')}</p>
                <div style="display:flex; flex-wrap:wrap; gap:0.5rem 1rem;">
                  {#each extraKoppelOpties as k (k.id)}
                    <label class="coupler-check" style="min-width: 10rem;">
                      <input type="checkbox" checked={k.active}
                        on:change={(e) => zetExtraKoppel(k.id, e.target.checked)} />
                      <span class="division-label">{k.name.replace(/\n/g, ' ')}</span>
                    </label>
                  {/each}
                </div>
              {/if}

              <!-- Eigen koppels: vrij interval en pizzicato. -->
              <CustomCouplers {organInfo} on:changed={eigenKoppelGewijzigd} />
            </div>

            <!-- ============ MIDI-koppelingen: overzicht + handmatig bewerken ============ -->
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'midi' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-bindings-editor_title">{$t('bindings.editor_title')}</h3>
              <p style="margin: 0 0 0.5rem; font-size: 0.7rem; color: var(--text-muted); line-height: 1.4;">
                {$t('bindings.editor_intro')}
              </p>
              {#if midiBindingsError}
                <p style="color: var(--error); font-size: 0.72rem; margin: 0 0 0.4rem;">{midiBindingsError}</p>
              {/if}
              <div class="midi-bindings-wrap">
                <table class="midi-bindings-table">
                  <thead>
                    <tr>
                      <th>{$t('bindings.col_target')}</th>
                      <th>{$t('bindings.col_type')}</th>
                      <th>{$t('settings.midi_channel')}</th>
                      <th>{$t('bindings.col_number')}</th>
                      <th>{$t('bindings.col_threshold')}</th>
                      <th></th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each midiBindingRows as row (`${row.preset_num}-${row.idx}`)}
                      <tr>
                        <td class="midi-bindings-doel" title={midiActionLabel(row.preset_num, $t, midiActions, displayOrgan, rangsFmt)}>
                          {midiActionLabel(row.preset_num, $t, midiActions, displayOrgan, rangsFmt)}{row.idx > 0 ? ` (${row.idx + 1})` : ''}
                        </td>
                        <td>
                          <select value={row.trigger_type} on:change={(e) => updateBindingRow(row, { type: e.target.value })}>
                            <option value="note">{$t('bindings.type_note')}</option>
                            <option value="cc">CC</option>
                            <option value="program">{$t('bindings.type_program')}</option>
                            <option value="ccbit">{$t('bindings.type_ccbit')}</option>
                            <option value="sysex">{$t('bindings.type_sysex')}</option>
                          </select>
                        </td>
                        <td>
                          {#if row.trigger_type === 'note'}
                            <span style="color: var(--text-muted);">—</span>
                          {:else}
                            <select
                              value={row.channel != null ? row.channel + 1 : ''}
                              on:change={(e) => updateBindingRow(row, { channel: e.target.value === '' ? '' : parseInt(e.target.value) })}
                            >
                              <option value="">{$t('settings.midi_all_channels')}</option>
                              {#each Array(16).fill().map((_, i) => i + 1) as ch}
                                <option value={ch}>{ch}</option>
                              {/each}
                            </select>
                          {/if}
                        </td>
                        <td style="white-space: nowrap;">
                          {#if row.trigger_type === 'sysex'}
                            <input type="text" class="pedal-range-input" style="width: 9rem;"
                              value={row.sysex_hex ?? ''}
                              placeholder="7D 01 04"
                              on:change={(e) => updateBindingRow(row, { sysexHex: e.target.value })}
                              title={$t('bindings.sysex_title')}
                            />
                          {:else}
                            <input type="number" min="0" max="127" class="pedal-range-input"
                              value={bindingNumber(row) ?? 0}
                              on:change={(e) => updateBindingRow(row, { number: parseInt(e.target.value) || 0 })}
                              title={row.trigger_type === 'note' ? $t('bindings.note_number') : (row.trigger_type === 'cc' || row.trigger_type === 'ccbit') ? $t('bindings.cc_number') : $t('bindings.program_number')}
                            />
                            {#if row.trigger_type === 'note'}
                              <span style="font-size: 0.65rem; color: var(--text-muted);">{midiToNoteName(bindingNumber(row) ?? 0)}</span>
                            {/if}
                          {/if}
                        </td>
                        <td>
                          {#if row.trigger_type === 'cc'}
                            <input type="number" min="0" max="127" class="pedal-range-input"
                              value={row.value ?? 64}
                              on:change={(e) => updateBindingRow(row, { value: parseInt(e.target.value) || 0 })}
                              title={$t('bindings.threshold_title')}
                            />
                          {:else if row.trigger_type === 'ccbit'}
                            <input type="number" min="0" max="6" class="pedal-range-input"
                              value={row.bit ?? 0}
                              on:change={(e) => updateBindingRow(row, { value: parseInt(e.target.value) || 0 })}
                              title={$t('bindings.bit_title')}
                            />
                          {:else}
                            <span style="color: var(--text-muted);">—</span>
                          {/if}
                        </td>
                        <td>
                          <button class="btn btn-ghost btn-sm swell-clear-btn" on:click={() => removeBindingRow(row)} title={$t('bindings.remove_title')}>&#x2715;</button>
                        </td>
                      </tr>
                    {:else}
                      <tr>
                        <td colspan="6" style="color: var(--text-muted); padding: 0.6rem;">
                          {$t('bindings.empty')}
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
              <!-- Nieuwe koppeling handmatig toevoegen -->
              <div style="display: flex; align-items: center; gap: 0.4rem; margin-top: 0.55rem; flex-wrap: wrap;">
                <span style="font-size: 0.72rem; color: var(--text-secondary);">{$t('bindings.new')}</span>
                <select bind:value={newBinding.code} style="max-width: 15rem;">
                  <option value="">{$t('bindings.choose_target')}</option>
                  <optgroup label={$t('bindings.group_functions')}>
                    {#each bindingTargets.functies as tgt}<option value={tgt.code}>{tgt.label}</option>{/each}
                  </optgroup>
                  {#if bindingTargets.trems.length}
                    <optgroup label={$t('bindings.group_tremulants')}>
                      {#each bindingTargets.trems as tgt}<option value={tgt.code}>{tgt.label}</option>{/each}
                    </optgroup>
                  {/if}
                  {#if bindingTargets.koppels.length}
                    <optgroup label={$t('couplers.title')}>
                      {#each bindingTargets.koppels as tgt}<option value={tgt.code}>{tgt.label}</option>{/each}
                    </optgroup>
                  {/if}
                  {#if bindingTargets.registers.length}
                    <optgroup label={$t('bindings.group_stops')}>
                      {#each bindingTargets.registers as tgt}<option value={tgt.code}>{tgt.label}</option>{/each}
                    </optgroup>
                  {/if}
                  {#if bindingTargets.pistons.length}
                    <optgroup label={$t('bindings.group_pistons')}>
                      {#each bindingTargets.pistons as tgt}<option value={tgt.code}>{tgt.label}</option>{/each}
                    </optgroup>
                  {/if}
                </select>
                <select bind:value={newBinding.type} title={$t('bindings.trigger_type_title')}>
                  <option value="note">{$t('bindings.type_note')}</option>
                  <option value="cc">CC</option>
                  <option value="program">{$t('bindings.type_program')}</option>
                </select>
                {#if newBinding.type !== 'note'}
                  <select bind:value={newBinding.channel} title={$t('bindings.channel_title')}>
                    <option value="">{$t('settings.eq_all_channels')}</option>
                    {#each Array(16).fill().map((_, i) => i + 1) as ch}
                      <option value={ch}>{$t('settings.midi_channel')} {ch}</option>
                    {/each}
                  </select>
                {/if}
                <input type="number" min="0" max="127" class="pedal-range-input" bind:value={newBinding.number}
                  title={$t('bindings.number_title')} />
                {#if newBinding.type === 'cc'}
                  <input type="number" min="0" max="127" class="pedal-range-input" bind:value={newBinding.value}
                    title={$t('bindings.threshold_new_title')} />
                {/if}
                <button class="btn btn-secondary btn-sm" on:click={addNewBindingUI}>{$t('bindings.add')}</button>
                <button class="btn btn-ghost btn-sm" on:click={refreshMidiBindingsFull} title={$t('bindings.reload_title')}>↻</button>
              </div>
            </div>
            {#if organInfo?.acoustics?.valid && organInfo.acoustics.enclosures?.length}
            <!-- Zwelkasten per rank uit de akoestische configuratie (0.8.92) -->
            <div class="settings-block" class:inst-verborgen={instTabOrgel !== 'midi' && instTabOrgel !== 'alles'}>
              <h3 class="settings-block-title" id="sec-settings-enclosures">{$t('acoustics.enclosures')}</h3>
              <p class="settings-hint">{$t('acoustics.enclosures_hint')}</p>
              {#each organInfo.acoustics.enclosures as enc (enc.id)}
                <div class="swell-config-row">
                  <span class="swell-config-label" title={enc.id}>{enc.name} · {enc.ranks} {$t('acoustics.ranks')} · {enc.pipes} {$t('acoustics.pipes')}</span>
                  <button class="btn btn-secondary midi-learn-btn swell-learn-btn" class:learning={learningSwellDivision === enc.swell_name}
                          on:click={() => learnSwellPedal(enc.swell_name)} disabled={learningSwellDivision !== null || crescendoLearning}>
                    {#if learningSwellDivision === enc.swell_name}
                      <span class="learning-indicator"></span>{$t('settings.midi_swell_learning')}
                    {:else if swellBindings[enc.swell_name]}
                      CC{swellBindings[enc.swell_name].cc_num}
                    {:else}
                      {$t('settings.midi_swell_learn')}
                    {/if}
                  </button>
                  {#if swellBindings[enc.swell_name]}
                    <button class="btn btn-ghost btn-sm" on:click={() => clearSwellBinding(enc.swell_name)} title={$t('settings.midi_swell_clear')}>{$t('settings.midi_swell_clear')}</button>
                  {/if}
                </div>
              {/each}
            </div>
            {/if}
          </div>

        </div>

        <!-- MIDI Speler -->
        <div style="margin-top: 1.5rem; max-width: 1200px;" class:inst-verborgen={instTabOrgel !== 'midi' && instTabOrgel !== 'alles'}>
          <div class="settings-block" style="padding: 0;">
            <MidiPlayer />
          </div>
        </div>

        <!-- Pijp-voicing (volle breedte onderaan) -->
        <div style="margin-top: 1.5rem; max-width: 1200px;" class:inst-verborgen={instTabOrgel !== 'klank' && instTabOrgel !== 'alles'}>
          <div class="settings-block" style="padding: 0;">
            <VoicingPanel organ={displayOrgan} on:persistSettings={() => dispatch('persistSettings')} />
          </div>
        </div>
      </div>

    {:else if activeView === 'algemene-instellingen' && !simpleMode}
      <!-- ============ ALGEMENE INSTELLINGEN ============ -->
      <div class="instellingen-view">
        <nav class="instellingen-nav" aria-label={$t('settings.nav_label')}>
          <button class="instellingen-nav-knop" class:actief={instTabAlg === 'audio'} on:click={() => zetInstTabAlg('audio')}>{$t('settings.nav_audio')}</button>
          <button class="instellingen-nav-knop" class:actief={instTabAlg === 'sampleset'} on:click={() => zetInstTabAlg('sampleset')}>{$t('settings.nav_samplefix')}</button>
          <button class="instellingen-nav-knop" class:actief={instTabAlg === 'midi'} on:click={() => zetInstTabAlg('midi')}>{$t('settings.nav_midi')}</button>
          <button class="instellingen-nav-knop" class:actief={instTabAlg === 'pistons'} on:click={() => zetInstTabAlg('pistons')}>{$t('settings.nav_knoppen')}</button>
          <button class="instellingen-nav-knop" class:actief={instTabAlg === 'weergave'} on:click={() => zetInstTabAlg('weergave')}>{$t('settings.nav_weergave')}</button>
          <button class="instellingen-nav-knop" class:actief={instTabAlg === 'over'} on:click={() => zetInstTabAlg('over')}>{$t('settings.nav_update')}</button>
          <button class="instellingen-nav-knop" class:actief={instTabAlg === 'alles'} on:click={() => zetInstTabAlg('alles')}>{$t('settings.nav_alles')}</button>
        </nav>
        {#if !organInfo}
          <!-- Zonder geladen orgel is dit de weg terug naar het startscherm.
               Stond er al sinds 0.4.0, maar hing achter "!displayOrgan" — en dat
               is nooit waar omdat buildDisplayOrgan terugvalt op het ingebouwde
               "Demo Orgel". Nu gekoppeld aan het échte orgel (organInfo). -->
          <div style="margin-bottom: 1rem;">
            <button class="btn btn-secondary btn-sm" on:click={() => { showOrganBrowser = true; dispatch('setView', 'orgel'); }}>
              {$t('nav.back_to_library')}
            </button>
          </div>
        {/if}
        <div class="instellingen-columns" class:enkel={instTabAlg !== 'alles'}>
          <!-- Kolom 1: Audio + MIDI devices -->
          <div class="instellingen-section">
            <!-- Audio Uitvoer -->
            <div class="settings-block" class:inst-verborgen={instTabAlg !== 'audio' && instTabAlg !== 'alles'}>
              <h3 class="settings-block-title" id="sec-settings-audio_output">{$t('settings.audio_output')}</h3>

              <!-- Host / driver -->
              <div class="audio-select-row">
                <label class="audio-select-label" for="audio-host">{$t('settings.audio_host')}</label>
                <select
                  id="audio-host"
                  class="temperament-select"
                  on:change={(e) => dispatch('selectAudioHost', e.target.value)}
                >
                  {#each audioHosts as h}
                    <option value={h} selected={h === selectedAudioHost}>{prettyHost(h, $t)}</option>
                  {/each}
                  {#if audioHosts.length === 0}
                    <option value="">—</option>
                  {/if}
                </select>
              </div>

              <!-- Output device -->
              <div class="device-select">
                {#each audioDevices as device}
                  <div
                    class="device-item"
                    class:selected={selectedAudioDevice === device.name}
                    on:click={() => dispatch('selectAudioDevice', device.name)}
                    on:keypress={(e) => e.key === 'Enter' && dispatch('selectAudioDevice', device.name)}
                    role="button"
                    tabindex="0"
                    title={device.name}
                  >
                    <div class="device-icon">
                      {#if deviceKind(device.name) === 'headphone'}
                        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                          <path d="M3 14v-2a9 9 0 0 1 18 0v2"/>
                          <path d="M21 16a2 2 0 0 1-2 2h-1v-6h1a2 2 0 0 1 2 2z"/>
                          <path d="M3 16a2 2 0 0 0 2 2h1v-6H5a2 2 0 0 0-2 2z"/>
                        </svg>
                      {:else if deviceKind(device.name) === 'speaker'}
                        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                          <rect x="6" y="2" width="12" height="20" rx="2"/>
                          <circle cx="12" cy="14" r="4"/>
                          <line x1="12" y1="6" x2="12.01" y2="6"/>
                        </svg>
                      {:else}
                        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                          <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/>
                          <path d="M15.54 8.46a5 5 0 0 1 0 7.07"/>
                          <path d="M19.07 4.93a10 10 0 0 1 0 14.14"/>
                        </svg>
                      {/if}
                    </div>
                    <div class="device-info">
                      <div class="device-name">{deviceLabel(device.name)}</div>
                      <div class="device-status">
                        {#if deviceSub(device.name)}{deviceSub(device.name)}{/if}
                        {#if device.is_default}{deviceSub(device.name) ? ' · ' : ''}{$t('settings.default_device')}{/if}
                      </div>
                    </div>
                  </div>
                {/each}
                {#if audioDevices.length === 0}
                  <div class="device-item" style="opacity: 0.5; cursor: default;">
                    <div class="device-icon">
                      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <line x1="1" y1="1" x2="23" y2="23"/>
                        <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/>
                      </svg>
                    </div>
                    <div class="device-info">
                      <div class="device-name">{$t('settings.no_audio_devices')}</div>
                    </div>
                  </div>
                {/if}
              </div>

              {#if isAsioHost}
                <!-- ASIO levert één apparaat; uitgang-keuze zit in het ASIO-paneel. -->
                <div class="audio-hint audio-hint-asio">
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" style="flex-shrink:0;margin-top:1px;">
                    <circle cx="12" cy="12" r="10"/>
                    <line x1="12" y1="16" x2="12" y2="12"/>
                    <line x1="12" y1="8" x2="12.01" y2="8"/>
                  </svg>
                  <span>{$t('settings.audio_asio_hint')}</span>
                </div>
              {/if}

              <!-- Beschikbare uitgangen van de nu geopende audio-uitgang -->
              <p style="margin: 0.5rem 0 0; font-size: 0.72rem; color: var(--text);">
                {$t('settings.audio_channels_available').replace('{n}', audioChannelCount).replace('{host}', audioHostActual || (audioStatus?.audio_host ?? '?'))}
              </p>
              <p style="margin: 0.15rem 0 0; font-size: 0.68rem; color: var(--text-muted); line-height: 1.35;">
                {$t('settings.audio_channels_hint')}{#if !isAsioHost} {$t('settings.audio_channels_hint_wasapi')}{/if}
              </p>

              <!-- Uitgangspaar (welke kanalen van het apparaat) -->
              {#if organInfo && outputChannelTotal > 2}
                <div class="audio-select-row" style="margin-top: 0.7rem;" title={$t('settings.output_pair_hint')}>
                  <label class="audio-select-label" for="audio-output-pair">{$t('settings.output_pair')}</label>
                  <select id="audio-output-pair" class="temperament-select" on:change={(e) => setOutputPair(e.target.value)}>
                    {#each Array(Math.floor(outputChannelTotal / 2)) as _, i}
                      <option value={String(i)} selected={outputPairSel === String(i)}>{i * 2 + 1}–{i * 2 + 2}</option>
                    {/each}
                    <option value="custom" selected={outputPairSel === 'custom'} disabled={outputPairSel !== 'custom'}>{$t('settings.output_pair_custom')}</option>
                  </select>
                </div>
              {/if}

              <!-- Testsignaal per uitgang: welke stekker zit in welke kast? -->
              {#if audioStatus && audioStatus.audio_running}
                <div style="margin-top: 0.7rem;">
                  <div class="audio-select-row">
                    <span class="audio-select-label">{$t('settings.test_signal')}</span>
                    <select class="temperament-select" bind:value={testSignaalSoort}
                      on:change={() => { if (testSignaalKanaal !== null) { const k = testSignaalKanaal; testSignaalKanaal = null; zetTestsignaal(k); } }}>
                      <option value={0}>{$t('settings.test_signal_pink')}</option>
                      <option value={1}>{$t('settings.test_signal_sine')}</option>
                    </select>
                  </div>
                  <div style="display:flex; flex-wrap:wrap; gap:0.3rem; margin-top:0.4rem;">
                    {#each Array(outputChannelTotal) as _, ch}
                      <button class="btn btn-sm" class:btn-active={testSignaalKanaal === ch}
                        on:click={() => zetTestsignaal(ch)}>
                        {ch + 1}{#if ch === 0} {$t('settings.test_signal_left')}{:else if ch === 1} {$t('settings.test_signal_right')}{/if}
                      </button>
                    {/each}
                  </div>
                  <p class="settings-hint" style="margin: 0.3rem 0 0;">{$t('settings.test_signal_hint')}</p>
                </div>
              {/if}

              <!-- Polyfonie -->
              <div class="audio-select-row" style="margin-top: 0.7rem;" title={$t('settings.polyphony_hint')}>
                <label class="audio-select-label" for="audio-polyphony">{$t('settings.polyphony')}</label>
                <select id="audio-polyphony" class="temperament-select" on:change={(e) => setPolyphony(e.target.value)}>
                  {#each POLYPHONY_CHOICES as n}
                    <option value={n} selected={(audioStatus?.polyphony || 1024) === n}>{n}{n === 1024 ? ` (${$t('settings.polyphony_default')})` : ''}</option>
                  {/each}
                </select>
              </div>

              <!-- Rekenkernen voor de mengloop -->
              <div class="audio-select-row" style="margin-top: 0.7rem;" title={$t('settings.mix_cores_hint')}>
                <label class="audio-select-label" for="audio-mix-cores">{$t('settings.mix_cores')}</label>
                <select id="audio-mix-cores" class="temperament-select" on:change={(e) => zetMixCores(e.target.value)}>
                  {#each Array(mixCores.max).fill().map((_, i) => i + 1) as n}
                    <option value={n} selected={mixCores.cores === n}>
                      {n === 1 ? $t('settings.mix_cores_one') : n}{n === mixCores.recommended ? ` (${$t('settings.mix_cores_recommended')})` : ''}
                    </option>
                  {/each}
                </select>
              </div>
              <p class="settings-hint" style="margin: 0.25rem 0 0;">
                {$t('settings.mix_cores_hint').replace('{n}', mixCores.physical)}
                {#if stemwerkAandeel !== null}
                  {' '}{$t('settings.mix_cores_share').replace('{p}', stemwerkAandeel)}
                {/if}
              </p>

              <!-- Realtime-prioriteit voor het mengen (D2) -->
              <label class="swell-toggle" style="margin-top: 0.7rem; display: flex; align-items: center; gap: 0.4rem;" title={$t('settings.mix_rt_hint')}>
                <input type="checkbox" checked={mixCores.realtime ? mixCores.realtime.ingesteld !== false : true} on:change={(e) => zetRealtime(e.target.checked)} />
                <span>{$t('settings.mix_rt')}</span>
              </label>
              {#if mixCores.realtime && mixCores.realtime.ingesteld && mixCores.realtime.zonder > 0}
                <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--warning, #d9a441); line-height: 1.35;">
                  {mixCores.realtime.reden === 'te_veel_werkers'
                    ? $t('settings.mix_rt_te_veel')
                    : $t('settings.mix_rt_geweigerd').replace('{n}', mixCores.realtime.os_fout)}
                </p>
              {:else if mixCores.realtime && mixCores.realtime.ingesteld && mixCores.realtime.gelukt > 0}
                <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--text-muted); line-height: 1.35;">
                  {$t('settings.mix_rt_actief').replace('{n}', mixCores.realtime.gelukt).replace('{klasse}', RT_KLASSE_NAMEN[mixCores.realtime.klasse] || mixCores.realtime.klasse)}
                </p>
              {/if}
              {#if audioStatus && audioStatus.audio_running}
                <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--text-muted); line-height: 1.35;">
                  {$t('settings.polyphony_load').replace('{load}', Math.round((audioStatus.render_load || 0) * 100)).replace('{peak}', Math.round((audioStatus.render_peak || 0) * 100))}
                </p>
              {/if}

              <!-- Geheugenplafond volgt het vrije geheugen (F1) -->
              <label class="swell-toggle" style="margin-top: 0.7rem; display: flex; align-items: center; gap: 0.4rem;" title={$t('settings.geheugen_volgt_vrij_hint')}>
                <input type="checkbox" checked={geheugen ? geheugen.volgt_vrij !== false : true} on:change={(e) => zetGeheugenVolgtVrij(e.target.checked)} />
                <span>{$t('settings.geheugen_volgt_vrij')}</span>
              </label>
              {#if geheugen && geheugen.totaal_mb}
                <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--text-muted); line-height: 1.35;">
                  {$t('settings.geheugen_status').replace('{vrij}', geheugen.beschikbaar_mb).replace('{totaal}', geheugen.totaal_mb).replace('{plafond}', geheugen.plafond_mb).replace('{ingesteld}', geheugen.plafond_instelling_mb)}
                </p>
              {/if}

              <!-- Basmanagement (F6) -->
              <label class="swell-toggle" style="margin-top: 0.7rem; display: flex; align-items: center; gap: 0.4rem;" title={$t('settings.bas_hint')}>
                <input type="checkbox" checked={bas.aan} on:change={(e) => zetBas({ aan: e.target.checked })} />
                <span>{$t('settings.bas_aan')}</span>
              </label>
              <p class="settings-hint" style="margin: 0.2rem 0 0;">{$t('settings.bas_hint')}</p>
              {#if bas.aan}
                <div class="audio-select-row" style="margin-top: 0.4rem;">
                  <label class="audio-select-label" for="bas-sub">{$t('settings.bas_sub')}</label>
                  <select id="bas-sub" class="temperament-select" on:change={(e) => zetBas({ sub_uitgang: Number(e.target.value) })}>
                    {#each Array.from({ length: basKanalen }, (_, i) => i + 1) as n}
                      <option value={n} selected={bas.sub_uitgang === n}>{n}</option>
                    {/each}
                  </select>
                </div>
                <div class="audio-select-row" style="margin-top: 0.4rem;">
                  <label class="audio-select-label" for="bas-kruis">{$t('settings.bas_kruis')}</label>
                  <input id="bas-kruis" type="number" min={bas.kruis_min_hz} max={bas.kruis_max_hz} step="5" style="flex: 0 0 5rem; width: 5rem;"
                    value={Math.round(bas.kruis_hz)} on:change={(e) => zetBas({ kruis_hz: Number(e.target.value) })} />
                </div>
                <div class="audio-select-row" style="margin-top: 0.4rem;">
                  <label class="audio-select-label" for="bas-niveau">{$t('settings.bas_niveau')}</label>
                  <input id="bas-niveau" type="number" min="-24" max="12" step="1" style="flex: 0 0 5rem; width: 5rem;"
                    value={Math.round(bas.sub_niveau_db)} on:change={(e) => zetBas({ sub_niveau_db: Number(e.target.value) })} />
                </div>
                {#if bas.sub_uitgang > basKanalen}
                  <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--warning, #d9a441); line-height: 1.35;">{$t('settings.bas_ongeldig')}</p>
                {/if}
              {/if}

              <!-- Stereo-samples -->
              <label class="swell-toggle" style="margin-top: 0.7rem; display: flex; align-items: center; gap: 0.4rem;" title={$t('settings.stereo_samples_hint')}>
                <input type="checkbox" checked={audioStatus ? audioStatus.stereo_samples !== false : true} on:change={(e) => setStereoSamples(e.target.checked)} />
                <span>{$t('settings.stereo_samples')}</span>
              </label>
              {#if stereoReloadHint}
                <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--warning, #d9a441); line-height: 1.35;">{$t('settings.reload_hint')}</p>
              {/if}

              <!-- Startbuffer per opname (0.8.92) -->
              <div class="audio-select-row" style="margin-top: 0.7rem;" title={$t('settings.preload_ms_hint')}>
                <label class="audio-select-label" for="preload-ms">{$t('settings.preload_ms')}</label>
                <select id="preload-ms" class="temperament-select" on:change={(e) => setPreloadMs(e.target.value)}>
                  {#each PRELOAD_KEUZES as ms, i}
                    <option value={ms} selected={preloadMs === ms}>{ms >= 1000 ? (ms / 1000) + ' s' : ms + ' ms'}{preloadGeheugen[i] ? ' · ' + formatGeheugen(preloadGeheugen[i]) : ''}</option>
                  {/each}
                </select>
              </div>
              <p class="settings-hint" style="margin: 0.2rem 0 0;">{$t('settings.preload_ms_hint')}</p>
              {#if preloadGeheugen.length}
                <p class="settings-hint" style="margin: 0.2rem 0 0;">{$t('settings.preload_ms_geheugen')}</p>
              {/if}
              {#if startbufferAdvies}
                <p class="settings-hint" style="margin: 0.2rem 0 0;">
                  {$t('settings.preload_advies').replace('{advies}', msTekst(startbufferAdvies.advies_ms)).replace('{p98}', startbufferAdvies.p98_ms >= 3000 ? '> 1,5 s' : startbufferAdvies.p98_ms + ' ms').replace('{n}', startbufferAdvies.opnamen)}
                  {#if startbufferAdvies.tekorten > 0}{' '}{$t('settings.preload_advies_tekort').replace('{n}', startbufferAdvies.tekorten)}{/if}
                  {#if startbufferAdvies.advies_ms !== preloadMs}
                    <button class="midi-learn-btn" style="margin-left: 0.3rem;" on:click={() => setPreloadMs(startbufferAdvies.advies_ms)}>{$t('settings.preload_advies_neem')}</button>
                  {/if}
                </p>
              {/if}

              <!-- Laden in twee stappen -->
              <label class="swell-toggle" style="margin-top: 0.7rem; display: flex; align-items: center; gap: 0.4rem;" title={$t('settings.laad_tweestap_hint')}>
                <input id="laad-tweestap" type="checkbox" checked={laadTweestap} on:change={(e) => zetLaadTweestap(e.target.checked)} />
                <span>{$t('settings.laad_tweestap')}</span>
              </label>
              <p class="settings-hint" style="margin: 0.2rem 0 0;">{$t('settings.laad_tweestap_hint')}</p>

              <!-- Samples in het geheugen (C2) -->
              <div class="audio-select-row" style="margin-top: 0.7rem;" title={$t('settings.sample_opslag_hint')}>
                <label class="audio-select-label" for="sample-opslag">{$t('settings.sample_opslag')}</label>
                <select id="sample-opslag" class="temperament-select" on:change={(e) => zetSampleOpslag(e.target.value)}>
                  <option value={0} selected={sampleOpslag === 0}>{$t('settings.sample_opslag_f32')}</option>
                  <option value={1} selected={sampleOpslag === 1}>{$t('settings.sample_opslag_16')}</option>
                  <option value={2} selected={sampleOpslag === 2}>{$t('settings.sample_opslag_24')}</option>
                </select>
              </div>
              <p class="settings-hint" style="margin: 0.2rem 0 0;">{$t('settings.sample_opslag_hint')}</p>
              {#if sampleOpslagHint}
                <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--warning, #d9a441); line-height: 1.35;">{$t('settings.reload_hint')}</p>
              {/if}

              <!-- Schijfcache van gedecodeerde samples (C2 fase 2) -->
              <label class="swell-toggle" style="margin-top: 0.7rem; display: flex; align-items: center; gap: 0.4rem;" title={$t('settings.schijfcache_hint')}>
                <input type="checkbox" checked={schijfcache.aan} on:change={(e) => zetSchijfcache(e.target.checked, schijfcache.max_gb)} />
                <span>{$t('settings.schijfcache')}</span>
              </label>
              <div class="audio-select-row" style="margin-top: 0.3rem;">
                <label class="audio-select-label" for="schijfcache-max">{$t('settings.schijfcache_max')}</label>
                <select id="schijfcache-max" class="temperament-select" disabled={!schijfcache.aan} on:change={(e) => zetSchijfcache(schijfcache.aan, e.target.value)}>
                  {#each SCHIJFCACHE_MAX_KEUZES as gb}
                    <option value={gb} selected={schijfcache.max_gb === gb}>{gb} GB</option>
                  {/each}
                </select>
              </div>
              <div style="margin-top: 0.3rem; display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap;">
                <span class="settings-hint" style="margin: 0;" title={schijfcache.map}>{$t('settings.schijfcache_in_gebruik').replace('{gb}', schijfcacheGb).replace('{n}', schijfcache.bestanden)}</span>
                <button class="midi-learn-btn" on:click={legeSchijfcache} disabled={schijfcache.bestanden === 0}>{$t('settings.schijfcache_legen')}</button>
                <button class="midi-learn-btn" on:click={laadSchijfcache}>↻</button>
              </div>
              <p class="settings-hint" style="margin: 0.2rem 0 0;">{$t('settings.schijfcache_hint')}</p>
              {#if preloadReloadHint}
                <p style="margin: 0.2rem 0 0; font-size: 0.68rem; color: var(--warning, #d9a441); line-height: 1.35;">{$t('settings.reload_hint')}</p>
              {/if}

              <!-- Buffer size + apply -->
              <div class="audio-select-row" style="margin-top: 0.7rem;">
                <label class="audio-select-label" for="audio-buffer">{$t('settings.audio_buffer')}</label>
                <select
                  id="audio-buffer"
                  class="temperament-select"
                  on:change={(e) => dispatch('selectBuffer', e.target.value ? Number(e.target.value) : null)}
                >
                  <option value="" selected={!selectedBufferFrames}>{$t('settings.audio_buffer_default')}</option>
                  {#each [32, 48, 64, 96, 128, 256, 512, 1024] as b}
                    <option value={b} selected={b === selectedBufferFrames}>{b} ({(b / 48).toFixed(1)} ms @48k){b < 64 ? ` — ${$t('settings.audio_buffer_fast_pc')}` : (b === 128 ? ` — ${$t('settings.audio_buffer_recommended')}` : '')}</option>
                  {/each}
                </select>
              </div>
              <p style="margin: 0.25rem 0 0; font-size: 0.68rem; color: var(--text-muted); line-height: 1.35;">{$t('settings.audio_buffer_hint')}</p>
              <div style="margin-top: 0.7rem;">
                <button class="btn btn-primary btn-sm" on:click={() => { dispatch('applyAudioOutput'); setTimeout(refreshAudioStatus, 1500); }}>
                  {$t('settings.audio_apply')}
                </button>
              </div>

              <!-- Actuele status + geschatte latentie -->
              {#if audioStatus && audioStatus.audio_running}
                <div style="margin-top: 0.6rem; padding: 0.45rem 0.6rem; background: var(--bg-elevated); border: 1px solid var(--accent-soft-2); border-radius: var(--radius-sm); font-size: 0.74rem; line-height: 1.5;">
                  <strong>{$t('settings.audio_current')}</strong>
                  {audioStatus.audio_host} · {audioStatus.audio_device || $t('settings.default_device')} ·
                  {audioStatus.sample_rate} Hz · {$t('settings.audio_current_channels').replace('{n}', audioStatus.channels || audioChannelCount)} ·
                  {audioStatus.buffer_frames > 0 ? $t('settings.audio_buffer_frames').replace('{n}', audioStatus.buffer_frames) : $t('settings.audio_buffer_driver_default')}
                  {#if audioLatencyMs !== null}
                    · <strong>{$t('settings.audio_latency_est').replace('{ms}', audioLatencyMs.toFixed(1))}</strong>
                  {:else}
                    · {$t('settings.audio_latency_driver_default')}
                  {/if}
                </div>
              {/if}
              <p style="margin: 0.5rem 0 0; font-size: 0.7rem; color: var(--text-muted); line-height: 1.4;">
                {$t('settings.audio_latency_hint')}
              </p>

              <!-- Uitvoerprofielen: snelle wissel speakers ↔ hoofdtelefoon -->
              <div style="margin-top: 0.85rem; padding-top: 0.75rem; border-top: var(--border-subtle);">
                <h4 style="margin: 0 0 0.35rem; font-size: 0.85rem;">{$t('settings.audio_profiles_title')}</h4>
                <p style="margin: 0 0 0.5rem; font-size: 0.7rem; color: var(--text-muted); line-height: 1.4;">
                  {$t('settings.audio_profiles_desc')}
                </p>
                {#each [['speakers', $t('settings.audio_profile_speakers')], ['headphones', $t('settings.audio_profile_headphones')]] as [kind, label]}
                  {@const prof = audioProfiles?.[kind]}
                  <div style="display:flex; align-items:center; gap:0.45rem; margin-bottom:0.4rem; flex-wrap:wrap;">
                    <strong style="font-size:0.78rem; width:7.5rem;">
                      {label}{audioProfiles?.active === kind ? ' ●' : ''}
                    </strong>
                    <span style="flex:1; font-size:0.72rem; color:var(--text-muted); min-width:10rem;">
                      {#if prof}
                        {prof.host || '?'} · {prof.device || $t('settings.default_device')}{prof.bufferFrames ? ` · ${$t('settings.audio_buffer_frames').replace('{n}', prof.bufferFrames)}` : ''}{prof.channels ? ` · ${$t('settings.audio_profile_incl_channels')}` : ''}
                      {:else}
                        {$t('settings.audio_profile_not_set')}
                      {/if}
                    </span>
                    <button class="btn btn-secondary btn-sm" style="font-size:0.7rem; padding:0.15rem 0.5rem;"
                      on:click={() => dispatch('saveAudioProfile', kind)}
                      title={$t('settings.audio_profile_save_title').replace('{name}', label)}
                    >{$t('settings.audio_profile_save')}</button>
                    {#if prof}
                      <button class="btn btn-secondary btn-sm" style="font-size:0.7rem; padding:0.15rem 0.5rem;"
                        on:click={() => dispatch('switchAudioProfile', kind)}
                        title={$t('settings.audio_profile_activate_title')}
                      >{$t('settings.audio_profile_activate')}</button>
                      <button class="btn btn-ghost btn-sm" style="font-size:0.7rem; padding:0.15rem 0.4rem;"
                        on:click={() => dispatch('clearAudioProfile', kind)}
                        title={$t('settings.audio_profile_clear')}
                      >✕</button>
                    {/if}
                  </div>
                {/each}
                <div style="display:flex; align-items:center; gap:0.5rem;">
                  <span style="font-size:0.72rem; color:var(--text-muted);">{$t('settings.audio_profile_midi_button')}</span>
                  <button
                    class="btn btn-ghost btn-sm"
                    class:learning={globalLearningAction === ACTION_AUDIO_PROFILE}
                    on:click={() => learnGlobalAction(ACTION_AUDIO_PROFILE)}
                    disabled={globalLearningAction !== null && globalLearningAction !== ACTION_AUDIO_PROFILE}
                    title={$t('settings.audio_profile_learn_title').replace('{n}', globalMidiBindings[ACTION_AUDIO_PROFILE] || 0)}
                    style="font-size:0.7rem; padding:0.2rem 0.5rem; border:1px solid {globalMidiBindings[ACTION_AUDIO_PROFILE] > 0 ? 'var(--midi-indicator)' : 'var(--accent-soft-2)'};"
                  >
                    {#if globalLearningAction === ACTION_AUDIO_PROFILE}
                      <span class="learning-indicator"></span>{$t('midi.learning_wait')}
                    {:else}
                      {$t('midi.learn_short').replace('{count}', globalMidiBindings[ACTION_AUDIO_PROFILE] || 0).replace('{max}', 4)}
                    {/if}
                  </button>
                </div>
              </div>

              <!-- Uitgangscorrectie per uitvoerprofiel (0.7.77): hoofdtelefoon/luidsprekers -->
              <div style="margin-top: 0.85rem; padding-top: 0.75rem; border-top: var(--border-subtle);">
                <h4 style="margin: 0 0 0.35rem; font-size: 0.85rem;">{$t('eq.output_title')}</h4>
                <p style="margin: 0 0 0.5rem; font-size: 0.7rem; color: var(--text-muted); line-height: 1.4;">
                  {$t('eq.output_hint')}
                </p>
                <div style="display:flex; align-items:center; gap:0.4rem; flex-wrap:wrap; margin-bottom:0.4rem;">
                  <span class="audio-select-label">{$t('eq.output_edit')}</span>
                  <span class="eq-unit-switch" style="display:inline-flex; gap:0.15rem;">
                    {#each [['speakers', $t('settings.audio_profile_speakers')], ['headphones', $t('settings.audio_profile_headphones')]] as [kind, label]}
                      <button class="btn btn-ghost btn-sm" class:active={outEqKind === kind} style="font-size:0.72rem; padding:0.1rem 0.5rem;"
                        on:click={() => kiesOutEqKind(kind)}>{label}{audioProfiles?.active === kind ? ' ●' : ''}</button>
                    {/each}
                  </span>
                  {#if outEq}
                    <label class="swell-toggle" style="margin:0 0 0 0.4rem;">
                      <input type="checkbox" checked={outEq.enabled} on:change={(e) => { outEq.enabled = e.target.checked; slaOutEqOp(); }} />
                      <span class="swell-toggle-label">{$t('settings.eq_enabled')}</span>
                    </label>
                    <button
                      class="btn btn-ghost btn-sm"
                      class:learning={globalLearningAction === ACTION_OUTPUT_EQ}
                      on:click={() => learnGlobalAction(ACTION_OUTPUT_EQ)}
                      disabled={globalLearningAction !== null && globalLearningAction !== ACTION_OUTPUT_EQ}
                      title={$t('eq.output_learn_title').replace('{n}', globalMidiBindings[ACTION_OUTPUT_EQ] || 0)}
                      style="font-size:0.7rem; padding:0.2rem 0.5rem; border:1px solid {globalMidiBindings[ACTION_OUTPUT_EQ] > 0 ? 'var(--midi-indicator)' : 'var(--accent-soft-2)'};"
                    >
                      {#if globalLearningAction === ACTION_OUTPUT_EQ}
                        <span class="learning-indicator"></span>{$t('midi.learning_wait')}
                      {:else}
                        {$t('midi.learn_short').replace('{count}', globalMidiBindings[ACTION_OUTPUT_EQ] || 0).replace('{max}', 4)}
                      {/if}
                    </button>
                    <EqPresetKiezer naam={outEq.preset_naam} gewijzigd={outEqGewijzigd} algemeen={eqAlgemeneProfielen} eigen={eigenVoorKiezer} soort={outEqKind}
                      on:apply={pasOutEqPresetToe} on:fout={(e) => (outEqMelding = e.detail)} on:fetchspeaker={haalLuidsprekerPresetOp}
                      on:saveown={(e) => bewaarEigenPreset(e.detail)} on:deleteown={(e) => verwijderEigenPreset(e.detail)} on:export={exporteerOutEq} />
                  {/if}
                </div>
                {#if outEq && audioProfiles?.active !== outEqKind}
                  <div class="settings-hint" style="color:var(--warning, #b8860b); display:flex; gap:0.5rem; align-items:center; flex-wrap:wrap;">
                    {$t('eq.output_not_active')}
                    <button class="btn btn-secondary btn-sm" style="font-size:0.7rem; padding:0.15rem 0.5rem;"
                      on:click={() => dispatch('switchAudioProfile', outEqKind)}>{$t('eq.output_activate')}</button>
                  </div>
                {/if}
                {#if outEqMelding}
                  <div class="settings-hint">{outEqMelding}</div>
                {/if}
                {#if outEq && outEq.enabled}
                  <div style="margin-top:0.5rem; display:flex; flex-direction:column; gap:0.5rem;">
                    <EqBanden bands={outEqBands} channelCount={audioChannelCount} unit={eqBwUnit} sampleRate={sampleRate || 48000} enabled={outEq.enabled}
                      preampDb={outEq.preamp_db} preampAuto={outEq.preamp_auto} preampEffectief={outEq.preamp_db} preampAutoWaarde={outEq.preamp_auto_waarde}
                      strength={Number.isFinite(Number(outEq.strength)) ? Number(outEq.strength) : 100}
                      on:strength={(e) => { outEq.strength = e.detail; voorvertoonOutEq(); slaOutEqStraks(); }}
                      on:change={(e) => { outEqBands = outEqBands; if (e.detail?.live) voorvertoonOutEq(); else slaOutEqStraks(); }}
                      on:preamp={outEqPreamp}
                      on:unit={(e) => setEqBwUnit(e.detail)}
                      on:add={(e) => { outEqBands = [...outEqBands, nieuweEqBand(e.detail)]; slaOutEqOp(); }}
                      on:remove={(e) => { outEqBands = outEqBands.filter((_, i) => i !== e.detail); slaOutEqOp(); }} />
                  </div>
                {/if}
              </div>

              <!-- Automatisch starten bij Windows -->
              <div style="margin-top: 0.85rem; padding-top: 0.75rem; border-top: var(--border-subtle);">
                <label class="swell-toggle" title={$t('general.autostart_title')}>
                  <input
                    type="checkbox"
                    checked={autostartEnabled}
                    on:change={(e) => dispatch('setAutostart', e.target.checked)}
                  />
                  <span>{$t('general.autostart')}</span>
                </label>
                <label class="swell-toggle" style="margin-top:0.4rem;" title={$t('general.auto_load_last_organ_title')}>
                  <input
                    type="checkbox"
                    checked={autoLoadLastOrgan}
                    on:change={(e) => dispatch('setAutoLoadLastOrgan', e.target.checked)}
                  />
                  <span>{$t('general.auto_load_last_organ')}</span>
                </label>
                <label class="swell-toggle" style="margin-top:0.4rem;" title={$t('settings.panel_close_quits_title')}>
                  <input
                    type="checkbox"
                    checked={panelCloseQuits}
                    on:change={(e) => dispatch('setPanelCloseQuits', e.target.checked)}
                  />
                  <span>{$t('settings.panel_close_quits')}</span>
                </label>
                <label class="swell-toggle" style="margin-top:0.4rem;" title={$t('general.restore_registration_title')}>
                  <input
                    type="checkbox"
                    checked={restoreRegistration}
                    on:change={(e) => dispatch('setRestoreRegistration', e.target.checked)}
                  />
                  <span>{$t('general.restore_registration')}</span>
                </label>
              </div>

              <!-- Automatisch MIDI-archief (0.7.38) -->
              <div style="margin-top: 0.85rem; padding-top: 0.75rem; border-top: var(--border-subtle);">
                <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:0.4rem;">
                  <span style="font-size:0.8rem; color:var(--text-secondary); font-weight:500;">{$t('midi_archive.title')}</span>
                  <span style="display:flex; align-items:center; gap:0.4rem; font-size:0.72rem; color:var(--text-muted);">
                    <span class="record-dot" class:on={archiveStatus.archiving}></span>
                    {#if !archiveCfg.enabled}
                      {$t('midi_archive.status_off')}
                    {:else if archiveStatus.archiving}
                      {$t('midi_archive.status_archiving').replace('{n}', String(archiveStatus.event_count)).replace('{t}', formatSeconds(archiveStatus.seconds))}
                    {:else}
                      {$t('midi_archive.status_idle')}
                    {/if}
                  </span>
                </div>
                <div style="font-size:0.72rem; color:var(--text-muted); margin-bottom:0.4rem;">{$t('midi_archive.subtitle')}</div>
                <label class="swell-toggle" title={$t('midi_archive.enabled_title')}>
                  <input
                    type="checkbox"
                    checked={archiveCfg.enabled}
                    on:change={(e) => { archiveCfg.enabled = e.target.checked; saveArchiveConfig(); }}
                  />
                  <span>{$t('midi_archive.enabled')}</span>
                </label>
                <div class="audio-select-row" style="margin-top:0.5rem;">
                  <label class="audio-select-label">{$t('midi_archive.folder')}</label>
                  <span style="flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; font-size:0.75rem;" title={archiveCfg.dir}>{archiveCfg.dir}</span>
                  <button class="btn btn-ghost btn-sm" on:click={chooseArchiveDir}>{$t('midi_archive.folder_choose')}</button>
                  <button class="btn btn-ghost btn-sm" on:click={openArchiveDir}>{$t('midi_archive.folder_open')}</button>
                  {#if !archiveCfg.dir_is_default}
                    <button class="btn btn-ghost btn-sm" on:click={resetArchiveDir}>{$t('midi_archive.folder_default')}</button>
                  {/if}
                </div>
                <!-- Eigen flex-rij (niet .audio-select-row: die zet flex:1 op inputs) -->
                <div style="display:flex; align-items:center; gap:0.6rem; margin-top:0.4rem; flex-wrap:wrap;" title={$t('midi_archive.limits_title')}>
                  <label class="audio-select-label" for="archive-silence">{$t('midi_archive.silence')}</label>
                  <input id="archive-silence" type="number" min="3" max="600" step="1" style="width:4.5rem;" bind:value={archiveCfg.silence_secs} on:change={saveArchiveConfig} />
                  <label class="audio-select-label" for="archive-min-notes">{$t('midi_archive.min_notes')}</label>
                  <input id="archive-min-notes" type="number" min="0" max="100" step="1" style="width:4rem;" bind:value={archiveCfg.min_notes} on:change={saveArchiveConfig} />
                  <label class="audio-select-label" for="archive-min-secs">{$t('midi_archive.min_secs')}</label>
                  <input id="archive-min-secs" type="number" min="0" max="600" step="1" style="width:4.5rem;" bind:value={archiveCfg.min_secs} on:change={saveArchiveConfig} />
                </div>
                {#if archiveStatus.last_error}
                  <div style="font-size:0.72rem; color:var(--error); margin-top:0.3rem;">{archiveStatus.last_error}</div>
                {/if}
                <div style="margin-top:0.6rem; font-size:0.75rem; color:var(--text-secondary);">{$t('midi_archive.recent')}</div>
                {#if archiveFiles.length === 0}
                  <div style="font-size:0.72rem; color:var(--text-muted);">{$t('midi_archive.empty')}</div>
                {:else}
                  <div style="display:flex; flex-direction:column; gap:0.2rem; margin-top:0.3rem;">
                    {#each archiveFiles as f (f.path)}
                      <div style="display:flex; align-items:center; gap:0.5rem; font-size:0.75rem;">
                        <span style="flex:1; min-width:0; overflow:hidden; text-overflow:ellipsis; white-space:nowrap;" title={f.path}>{f.name}</span>
                        <span style="color:var(--text-muted); white-space:nowrap;">{fmtEpoch(f.modified_epoch)} · {Math.max(1, Math.round(f.size_bytes / 1024))} kB</span>
                        <button class="btn btn-ghost btn-sm" on:click={() => playArchiveFile(f)}>{$t('midi_archive.play')}</button>
                        <button class="btn btn-ghost btn-sm" on:click={() => deleteArchiveFile(f)}>{$t('midi_archive.delete')}</button>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>

              <!-- Afstandsbediening in het netwerk (0.7.38) -->
              <div style="margin-top: 0.85rem; padding-top: 0.75rem; border-top: var(--border-subtle);">
                <label class="swell-toggle" title={$t('remote.enable_title')}>
                  <input
                    type="checkbox"
                    checked={remote.enabled}
                    disabled={remoteBusy}
                    on:change={(e) => setRemoteEnabled(e.target.checked)}
                  />
                  <span>{$t('remote.enable')}</span>
                </label>
                <div style="display:flex; align-items:center; gap:0.5rem; margin-top:0.4rem; flex-wrap:wrap;">
                  <span style="font-size:0.8rem; color:var(--text-secondary);">{$t('remote.port')}</span>
                  <input type="number" min="1024" max="65535" bind:value={remotePortInput} disabled={remote.enabled} style="width:6rem;" />
                  <button class="btn btn-ghost btn-sm" on:click={newRemoteToken}>{$t('remote.new_token')}</button>
                  <span style="font-size:0.75rem; color:{remote.running ? 'var(--success)' : 'var(--text-muted)'};">{remote.running ? $t('remote.running') : $t('remote.stopped')}</span>
                </div>
                {#if remote.enabled && remote.running}
                  <div style="margin-top:0.4rem; font-size:0.8rem; color:var(--text-secondary);">{$t('remote.url_label')}</div>
                  {#if remote.urls.length > 1}
                    <p style="margin:0.2rem 0 0.3rem; font-size:0.75rem; color:var(--text-muted);">{$t('remote.multi_hint')}</p>
                  {/if}
                  {#if remote.urls.length === 0}
                    <p style="margin:0.2rem 0 0; font-size:0.75rem; color:var(--text-muted);">{$t('remote.no_lan_ip')}</p>
                  {/if}
                  <!-- Per adres een eigen QR; de tablet scant de werkende (0.8.97). {@html} is veilig: de SVG komt uit de eigen qrcode-crate, niet uit gebruikersinvoer. -->
                  <div style="display:flex; flex-wrap:wrap; gap:0.8rem; margin-top:0.4rem;">
                    {#each remote.urls as u, i}
                      <div style="display:flex; flex-direction:column; align-items:center; max-width:220px;">
                        {#if (remote.qrs ? remote.qrs[i] : null) || (i === 0 && remote.qr_svg)}
                          <div style="background:#fff; padding:8px; width:196px; border-radius:6px;">{@html (remote.qrs ? remote.qrs[i] : null) || remote.qr_svg}</div>
                        {/if}
                        <div style="font-family:'JetBrains Mono',monospace; font-size:0.78rem; user-select:text; margin-top:0.3rem; text-align:center; word-break:break-all;">{u}</div>
                      </div>
                    {/each}
                  </div>
                  <p style="margin:0.5rem 0 0; font-size:0.72rem; color:var(--text-muted);">{$t('remote.help_unreachable')}</p>
                {/if}
                {#if remote.error}
                  <p style="margin:0.3rem 0 0; font-size:0.75rem; color:var(--error);">{remote.error}</p>
                {/if}
                <!-- Welke onderdelen staan op het externe scherm (0.7.39)?
                     De rest van de indeling (volgorde van divisies/registers,
                     zichtbare koppels, koppelplaatsing, knopvorm) volgt
                     automatisch het orgelscherm. -->
                {#if !secondary}
                  <div style="margin-top:0.7rem; padding-top:0.6rem; border-top: var(--border-subtle);">
                    <span style="font-size:0.8rem; color:var(--text-secondary); font-weight:500;">{$t('remote.parts_title')}</span>
                    <div style="display:flex; flex-wrap:wrap; gap:0.2rem 1rem; margin-top:0.3rem;">
                      <label class="swell-toggle" style="margin:0;">
                        <input type="checkbox" checked={remoteParts.couplers !== false} on:change={(e) => setRemotePart('couplers', e.target.checked)} />
                        <span>{$t('remote.part_couplers')}</span>
                      </label>
                      <label class="swell-toggle" style="margin:0;">
                        <input type="checkbox" checked={remoteParts.tremulant !== false} on:change={(e) => setRemotePart('tremulant', e.target.checked)} />
                        <span>{$t('remote.part_tremulant')}</span>
                      </label>
                      <label class="swell-toggle" style="margin:0;">
                        <input type="checkbox" checked={remoteParts.setzer !== false} on:change={(e) => setRemotePart('setzer', e.target.checked)} />
                        <span>{$t('remote.part_setzer')}</span>
                      </label>
                      <label class="swell-toggle" style="margin:0;">
                        <input type="checkbox" checked={remoteParts.volume !== false} on:change={(e) => setRemotePart('volume', e.target.checked)} />
                        <span>{$t('remote.part_volume')}</span>
                      </label>
                      <label class="swell-toggle" style="margin:0;">
                        <input type="checkbox" checked={remoteParts.panic !== false} on:change={(e) => setRemotePart('panic', e.target.checked)} />
                        <span>{$t('remote.part_panic')}</span>
                      </label>
                    </div>
                    <!-- Op organInfo, niet op displayOrgan: dat laatste valt terug
                         op het ingebouwde "Demo Orgel" en is dus nooit leeg —
                         zonder geladen orgel stonden hier vinkjes voor divisies
                         die niet bestaan. Zelfde criterium als de terug-knop. -->
                    {#if organInfo && organInfo.divisions && organInfo.divisions.length > 0}
                      <div style="margin-top:0.45rem; font-size:0.78rem; color:var(--text-secondary);">{$t('remote.parts_divisions')}</div>
                      <div style="display:flex; flex-wrap:wrap; gap:0.2rem 1rem; margin-top:0.2rem;">
                        {#each organInfo.divisions as d (d.name)}
                          <label class="swell-toggle" style="margin:0;">
                            <input type="checkbox" checked={remoteDivisions[d.name] !== false} on:change={(e) => toggleRemoteDivision(d.name, e)} />
                            <span>{d.name}</span>
                          </label>
                        {/each}
                      </div>
                    {/if}
                    <p style="margin:0.35rem 0 0; font-size:0.7rem; color:var(--text-muted); line-height:1.4;">{$t('remote.parts_hint')}</p>
                  </div>
                {/if}
                <p style="margin:0.4rem 0 0; font-size:0.7rem; color:var(--text-muted); line-height:1.4;">{$t('remote.hint')}</p>
              </div>

              <!-- Sample Rate info -->
              <div style="margin-top: 0.85rem; padding-top: 0.75rem; border-top: var(--border-subtle);">
                <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.4rem;">
                  <span style="font-size: 0.8rem; color: var(--text-secondary); font-weight: 500;">{$t('settings.sample_rate')}</span>
                  <span style="font-family: 'JetBrains Mono', monospace; font-size: 0.85rem; color: {sampleRate >= 88200 ? 'var(--success)' : 'var(--text)'};">
                    {sampleRate > 0 ? `${sampleRate.toLocaleString()} Hz` : '—'}
                    {#if sampleRate >= 88200} (HD){/if}
                  </span>
                </div>
                <div class="audio-select-row" style="margin-bottom: 0.4rem;">
                  <label class="audio-select-label" for="audio-rate">{$t('settings.sample_rate_choose')}</label>
                  <select id="audio-rate" class="temperament-select"
                    on:change={(e) => dispatch('selectSampleRate', e.target.value ? Number(e.target.value) : null)}>
                    <option value="" selected={!selectedSampleRate}>{$t('settings.sample_rate_device_default')}</option>
                    {#each (supportedSampleRates.length > 0 ? supportedSampleRates : [44100, 48000, 88200, 96000]) as r}
                      <option value={r} selected={r === selectedSampleRate}>{r.toLocaleString()} Hz{r >= 88200 ? ' (HD)' : ''}</option>
                    {/each}
                  </select>
                </div>
                <div style="display: flex; align-items: center; gap: 0.5rem; margin-bottom: 0.3rem;">
                  <button class="btn btn-ghost btn-sm" on:click={loadSupportedSampleRates}>
                    {$t('settings.supported_rates')}
                  </button>
                  {#if supportedSampleRates.length > 0}
                    <span style="font-size: 0.72rem; color: var(--text-muted);">
                      {supportedSampleRates.map(r => r.toLocaleString()).join(' • ')} Hz
                    </span>
                  {/if}
                </div>
                <p class="settings-hint" style="margin: 0 0 0.3rem;">{$t('settings.sample_rate_apply_hint')}</p>
                <p style="margin: 0; font-size: 0.7rem; color: var(--text-muted); line-height: 1.4;">
                  {$t('settings.sample_rate_hint')}
                </p>
              </div>
            </div>

            <!-- Sampleset: aanloop-stilte bijsnijden -->
            <div class="settings-block" class:inst-verborgen={instTabAlg !== 'sampleset' && instTabAlg !== 'alles'}>
              <h3 class="settings-block-title" id="sec-settings-sampleset_title">{$t('settings.sampleset_title')}</h3>
              {#if !samplesetDir(organInfo)}
                <p style="font-size:0.75rem; color:var(--text-muted);">{$t('settings.sampleset_no_organ')}</p>
              {:else}
                <p style="font-size:0.72rem; color:var(--text-muted); line-height:1.4; margin:0 0 0.5rem;">{$t('settings.sampleset_desc')}</p>
                <div class="audio-select-row">
                  <label class="audio-select-label" for="ss-thr">{$t('settings.sampleset_threshold')}</label>
                  <input id="ss-thr" type="number" class="temperament-select" style="width:6rem;" bind:value={samplesetThresholdDb} min="-90" max="-20" step="1" />
                </div>
                <div class="audio-select-row" style="margin-top:0.5rem;">
                  <label class="audio-select-label" for="ss-pre">{$t('settings.sampleset_preroll')}</label>
                  <input id="ss-pre" type="number" class="temperament-select" style="width:6rem;" bind:value={samplesetPrerollMs} min="0" max="50" step="1" />
                </div>
                <div style="display:flex; gap:0.5rem; margin-top:0.7rem; flex-wrap:wrap;">
                  <button class="btn btn-secondary btn-sm" on:click={scanSampleset} disabled={samplesetBusy}>{$t('settings.sampleset_scan')}</button>
                  <button class="btn btn-primary btn-sm" on:click={trimSampleset} disabled={samplesetBusy || !samplesetScan || samplesetScan.files_with_silence === 0}>{$t('settings.sampleset_trim')}</button>
                </div>
                {#if samplesetBusy}
                  <p style="font-size:0.75rem; color:var(--text-secondary); margin-top:0.5rem;">{$t('settings.sampleset_busy')}</p>
                {/if}
                {#if samplesetScan}
                  <div style="margin-top:0.6rem; font-size:0.76rem;">
                    <div>{$t('settings.sampleset_scanned')}: {samplesetScan.files_scanned} · {$t('settings.sampleset_with_silence')}: <strong>{samplesetScan.files_with_silence}</strong> · {$t('settings.sampleset_total')}: {fmtMs(samplesetScan.total_leading_ms)}</div>
                    {#if samplesetScan.items.length > 0}
                      <ul style="margin:0.3rem 0 0; padding-left:1rem; max-height:140px; overflow:auto; color:var(--text-secondary);">
                        {#each samplesetScan.items.slice(0, 12) as it}
                          <li>{it.rel_path} — {fmtMs(it.leading_ms)}</li>
                        {/each}
                      </ul>
                      {#if samplesetScan.items.length > 12}
                        <div style="color:var(--text-muted);">… +{samplesetScan.items.length - 12}</div>
                      {/if}
                    {/if}
                    {#if samplesetScan.errors.length > 0}
                      <div style="color:var(--error); margin-top:0.3rem;">{samplesetScan.errors.length} ⚠</div>
                    {/if}
                  </div>
                {/if}
                {#if samplesetTrim}
                  <div style="margin-top:0.5rem; font-size:0.76rem; color:var(--success);">
                    {$t('settings.sampleset_trimmed')}: {samplesetTrim.files_trimmed} ({fmtMs(samplesetTrim.total_trimmed_ms)}) · {$t('settings.sampleset_backup')}: {samplesetTrim.backup_dir}
                  </div>
                {/if}
              {/if}
            </div>

            <!-- Sampleset: loops detecteren + inbakken -->
            <div class="settings-block" class:inst-verborgen={instTabAlg !== 'sampleset' && instTabAlg !== 'alles'}>
              <h3 class="settings-block-title" id="sec-settings-loops_title">{$t('settings.loops_title')}</h3>
              {#if !samplesetDir(organInfo)}
                <p style="font-size:0.75rem; color:var(--text-muted);">{$t('settings.sampleset_no_organ')}</p>
              {:else}
                <p style="font-size:0.72rem; color:var(--text-muted); line-height:1.4; margin:0 0 0.5rem;">
                  {$t('settings.loops_desc')}
                </p>
                <label class="audio-select-row" style="cursor:pointer;">
                  <input type="checkbox" bind:checked={loopOnlyMissing} />
                  <span class="audio-select-label" style="margin-left:0.4rem;">{$t('settings.loops_only_missing')}</span>
                </label>
                <div style="display:flex; gap:0.5rem; margin-top:0.7rem; flex-wrap:wrap;">
                  <button class="btn btn-secondary btn-sm" on:click={scanLoops} disabled={loopBusy}>{$t('settings.sampleset_scan')}</button>
                  <button class="btn btn-primary btn-sm" on:click={applyLoops} disabled={loopBusy || !loopScan || loopScan.files_loopable === 0}>{$t('settings.loops_apply')}</button>
                </div>
                {#if loopBusy}
                  <p style="font-size:0.75rem; color:var(--text-secondary); margin-top:0.5rem;">{$t('settings.sampleset_busy')}</p>
                {/if}
                {#if loopScan}
                  <div style="margin-top:0.6rem; font-size:0.76rem;">
                    <div>{$t('settings.loops_wavs')}: {loopScan.files_scanned} · {$t('settings.loops_without_loop')}: <strong>{loopScan.files_without_loop}</strong> · {$t('settings.loops_loopable')}: <strong>{loopScan.files_loopable}</strong></div>
                    {#if loopScan.errors.length > 0}
                      <div style="color:var(--error); margin-top:0.3rem;">{loopScan.errors.length} ⚠</div>
                    {/if}
                  </div>
                {/if}
                {#if loopApply}
                  <div style="margin-top:0.5rem; font-size:0.76rem; color:var(--success);">
                    {$t('settings.loops_written')}: {loopApply.files_looped} · {$t('settings.loops_skipped')}: {loopApply.files_skipped} · {$t('settings.sampleset_backup')}: {loopApply.backup_dir}
                  </div>
                {/if}
              {/if}
            </div>

            <!-- MIDI Invoer -->
            <div class="settings-block" class:inst-verborgen={instTabAlg !== 'midi' && instTabAlg !== 'alles'}>
              <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.5rem;">
                <h3 class="settings-block-title" style="margin: 0;" id="sec-settings-midi_input">{$t('settings.midi_input')}</h3>
                <button class="btn btn-ghost btn-sm" on:click={() => dispatch('refreshMidiInputs')} title={$t('settings.midi_refresh')}>
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M23 4v6h-6M1 20v-6h6"/>
                    <path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/>
                  </svg>
                  {$t('settings.midi_refresh')}
                </button>
              </div>
              <p style="margin:0 0 0.5rem; font-size:0.8rem; color: var(--text-muted);">{$t('settings.midi_device_channel_hint')}</p>
              <div class="device-select">
                {#each midiDevices.filter(d => d.is_input) as device}
                  <div
                    class="device-item"
                    class:selected={selectedMidiDevice === device.name}
                    on:click={() => dispatch('connectMidi', device.name)}
                    on:keypress={(e) => e.key === 'Enter' && dispatch('connectMidi', device.name)}
                    role="button"
                    tabindex="0"
                  >
                    <div class="device-icon">
                      {#if device.is_bluetooth}
                        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" style="stroke: var(--led-blue);" stroke-width="2">
                          <path d="M6.5 6.5l11 11L12 23V1l5.5 5.5-11 11"/>
                        </svg>
                      {:else}
                        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                          <rect x="2" y="10" width="20" height="10" rx="2"/>
                          <circle cx="6" cy="15" r="1.5" fill="currentColor"/>
                          <circle cx="10" cy="15" r="1.5" fill="currentColor"/>
                          <circle cx="14" cy="15" r="1.5" fill="currentColor"/>
                          <circle cx="18" cy="15" r="1.5" fill="currentColor"/>
                          <path d="M6 10V6a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v4"/>
                        </svg>
                      {/if}
                    </div>
                    <div class="device-info">
                      <div class="device-name">
                        {device.name}
                        {#if device.is_bluetooth}
                          <span class="bt-badge">BT</span>
                        {/if}
                      </div>
                      <div class="device-status">
                        {#if selectedMidiDevice === device.name}
                          <span style="color: var(--success);">{$t('midi.connected')}</span>
                        {:else}
                          {$t('midi.connect_hint')}
                        {/if}
                      </div>
                      <div class="device-channel" style="margin-top:0.3rem; font-size:0.8rem; color: var(--text-secondary);"
                        role="group" on:click|stopPropagation={() => {}} on:keydown|stopPropagation={() => {}}>
                        <label>{$t('settings.midi_device_channel')}:
                          <select on:change={(e) => setDeviceChannel(device.name, e.currentTarget.value)}>
                            <option value="" selected={deviceChannels[device.name] === undefined || deviceChannels[device.name] === null}>{$t('settings.midi_device_channel_default')}</option>
                            {#each Array(16) as _, i}
                              <option value={i} selected={deviceChannels[device.name] === i}>{i + 1}</option>
                            {/each}
                          </select>
                        </label>
                      </div>
                    </div>
                  </div>
                {/each}
                {#if midiDevices.filter(d => d.is_input).length === 0}
                  <div class="device-item" style="opacity: 0.5; cursor: default;">
                    <div class="device-icon">
                      <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <line x1="1" y1="1" x2="23" y2="23"/>
                        <rect x="2" y="10" width="20" height="10" rx="2"/>
                      </svg>
                    </div>
                    <div class="device-info">
                      <div class="device-name">{$t('settings.midi_no_input_devices')}</div>
                      <div class="device-status">{$t('settings.midi_connect_keyboard')}</div>
                    </div>
                  </div>
                {/if}
              </div>
              <!-- Bluetooth LE MIDI -->
              <div class="ble-midi-section">
                <div style="display: flex; justify-content: space-between; align-items: center; margin-bottom: 0.4rem;">
                  <h4 style="margin: 0; font-size: 0.85rem; color: var(--led-blue);">
                    {$t('settings.midi_bluetooth_section')}
                    {#if bleMessageCount > 0}
                      <span class="ble-activity">● {bleMessageCount} {$t('settings.midi_messages')}</span>
                    {/if}
                  </h4>
                  <button class="btn btn-secondary btn-sm" on:click={scanBleMidi} disabled={bleScanning}>
                    {bleScanning ? $t('settings.midi_bluetooth_scanning') : $t('settings.midi_bluetooth_scan')}
                  </button>
                </div>
                {#if bleDevices.length > 0}
                  <div class="device-select">
                    {#each bleDevices as device}
                      <div class="device-item" class:selected={device.connected}
                        on:click={() => toggleBleDevice(device)}
                        on:keypress={(e) => e.key === 'Enter' && toggleBleDevice(device)}
                        role="button" tabindex="0">
                        <div class="device-icon">
                          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" style="stroke: var(--led-blue);" stroke-width="2">
                            <path d="M6.5 6.5l11 11L12 23V1l5.5 5.5-11 11"/>
                          </svg>
                        </div>
                        <div class="device-info">
                          <div class="device-name">{device.name} <span class="bt-badge">BLE</span></div>
                          <div class="device-status">
                            {#if device.connected}
                              <span style="color: var(--success);">{$t('midi.connected')}</span>
                            {:else if device.rssi !== null}
                              {device.rssi} dBm — {$t('midi.connect_hint')}
                            {:else}
                              {$t('midi.connect_hint')}
                            {/if}
                          </div>
                        </div>
                      </div>
                    {/each}
                  </div>
                {:else}
                  <div class="bt-help" style="margin-top: 0.3rem; font-size: 0.72rem;">
                    <strong>{$t('settings.midi_bluetooth_help_strong')}</strong> {$t('settings.midi_bluetooth_help')}
                  </div>
                {/if}
              </div>
            </div>

            <!-- Terugkoppeling: MIDI-uit naar de fysieke console (registerlampen/display) -->
            <div class="settings-block" class:inst-verborgen={instTabAlg !== 'midi' && instTabAlg !== 'alles'}>
              <h3 class="settings-block-title" id="sec-feedback-title">{$t('feedback.title')}</h3>
              <p class="settings-hint" style="margin: 0 0 0.5rem;">
                {$t('feedback.desc')}
              </p>
              <div class="audio-select-row">
                <label class="audio-select-label" for="fb-protocol">{$t('feedback.protocol')}</label>
                <select id="fb-protocol" class="temperament-select" bind:value={fbProtocol} on:change={fbApplyConfig}>
                  <option value="off">{$t('feedback.protocol_off')}</option>
                  <option value="note">{$t('feedback.protocol_note')}</option>
                  <option value="lcd">{$t('feedback.protocol_lcd')}</option>
                  <option value="johannus">{$t('feedback.protocol_johannus')}</option>
                </select>
              </div>
              {#if fbProtocol !== 'off'}
                <div class="audio-select-row">
                  <label class="audio-select-label" for="fb-port">{$t('feedback.midi_output')}</label>
                  <select id="fb-port" class="temperament-select" bind:value={fbPort} on:change={fbApplyConfig}>
                    <option value="">{$t('feedback.choose_port')}</option>
                    {#each fbOutputs as p}<option value={p}>{p}</option>{/each}
                  </select>
                </div>
                <div class="audio-select-row">
                  <label class="audio-select-label" for="fb-channel">{$t('settings.midi_channel')}</label>
                  <input id="fb-channel" class="temperament-select" type="number" min="1" max="16"
                    bind:value={fbChannel} on:change={fbApplyConfig} style="width: 5rem;" />
                </div>
                {#if fbProtocol === 'note'}
                  <div class="audio-select-row">
                    <label class="audio-select-label" for="fb-basenote">{$t('feedback.base_note')}</label>
                    <input id="fb-basenote" class="temperament-select" type="number" min="0" max="127"
                      bind:value={fbBaseNote} on:change={fbApplyConfig} style="width: 5rem;" />
                  </div>
                  <p class="settings-hint" style="margin: 0.2rem 0 0;">
                    {$t('feedback.base_note_hint')}
                  </p>
                  <button class="btn btn-ghost btn-sm" style="margin-top: 0.3rem;" on:click={() => fbShowLearnList = !fbShowLearnList}>
                    {fbShowLearnList ? $t('feedback.hide_learn_list') : $t('feedback.learn_per_stop')}
                    {Object.keys(fbLearnedNotes).length ? ` ${$t('feedback.learned_count').replace('{n}', Object.keys(fbLearnedNotes).length)}` : ''}
                  </button>
                  {#if fbShowLearnList}
                    <div style="display: flex; gap: 0.5rem; margin: 0.4rem 0;">
                      <button class="btn btn-secondary btn-sm" on:click={fbLearnAllSeq} disabled={!!fbLearningId && !fbLearnAll}>
                        {fbLearnAll ? $t('feedback.learn_stop') : $t('feedback.learn_all')}
                      </button>
                      <button class="btn btn-ghost btn-sm" on:click={fbClearLearned} disabled={!Object.keys(fbLearnedNotes).length}>{$t('feedback.learn_clear')}</button>
                    </div>
                    {#if fbLearningId}
                      <p class="settings-hint" style="color: var(--warning, #db5);">
                        {$t('feedback.learn_prompt')}
                      </p>
                    {/if}
                    <div class="fb-learn-list">
                      {#each fbRegList as r (r.id)}
                        <div class="fb-learn-row" class:learning={fbLearningId === r.id}>
                          <span class="fb-learn-name" title={r.name}>{r.name}</span>
                          <span class="fb-learn-note">{r.learned != null ? $t('feedback.note_n').replace('{n}', r.learned) : $t('feedback.auto_n').replace('{n}', r.auto)}</span>
                          <button class="btn btn-ghost btn-sm" on:click={() => fbLearnOne(r.id)} disabled={!!fbLearningId}>
                            {fbLearningId === r.id ? '…' : $t('learn.learn')}
                          </button>
                        </div>
                      {/each}
                    </div>
                  {/if}
                {/if}
                <div style="display: flex; gap: 0.5rem; margin-top: 0.5rem;">
                  <button class="btn btn-secondary btn-sm" on:click={fbApplyConfig} disabled={fbBusy}>
                    {fbBusy ? $t('feedback.busy') : $t('feedback.apply_connect')}
                  </button>
                  <button class="btn btn-ghost btn-sm" on:click={fbAllOff}>{$t('feedback.all_off')}</button>
                  <button class="btn btn-ghost btn-sm" on:click={fbRefreshOutputs} title={$t('feedback.refresh_ports')}>↻</button>
                </div>
                <p class="settings-hint" style="margin: 0.4rem 0 0;">
                  {#if fbConfigured}
                    <span style="color: var(--success);">{$t('feedback.active')}</span> {$t('feedback.active_desc')}
                  {:else}
                    {$t('feedback.inactive_hint')}
                  {/if}
                </p>
              {/if}
            </div>

            <!-- Consoleknoppen (pistons): vaste functies inleerbaar op één plek -->
            <div class="settings-block" class:inst-verborgen={instTabAlg !== 'pistons' && instTabAlg !== 'alles'}>
              <h3 class="settings-block-title" id="sec-pistons-learn_title">{$t('pistons.learn_title')}</h3>
              <p class="settings-hint" style="margin: 0 0 0.5rem;">
                {$t('pistons.learn_desc')}
              </p>
              <button class="btn btn-ghost btn-sm" on:click={() => { showActionLearnList = !showActionLearnList; if (showActionLearnList) refreshMidiBindingsFull(); }}>
                {showActionLearnList ? $t('pistons.hide_list') : $t('pistons.learn_buttons')}
              </button>
              {#if showActionLearnList}
                {#if globalLearningAction != null}
                  <p class="settings-hint" style="color: var(--warning, #db5); margin: 0.4rem 0 0;">
                    {$t('pistons.learn_prompt')}
                  </p>
                {/if}
                <div class="fb-learn-list" style="margin-top: 0.4rem; max-height: 65vh;">
                  {#each GLOBAL_ACTIONS as a (a.code)}
                    <div class="fb-learn-row" data-actie={a.code} class:learning={globalLearningAction === a.code} class:ingedrukt={ingedrukteActie === a.code}>
                      <span class="fb-learn-name">{a.name}</span>
                      <span class="fb-learn-note" class:mislukt={leerUitslag?.code === a.code && !leerUitslag.gelukt}>{leerUitslag?.code === a.code && !leerUitslag.gelukt ? $t('pistons.learn_none') : actionBound[a.code] ? $t('pistons.learned') : '—'}</span>
                      <button class="btn btn-ghost btn-sm" on:click={() => globalLearningAction === a.code ? annuleerActieLeren() : learnGlobalAction(a.code)} disabled={globalLearningAction != null && globalLearningAction !== a.code}>
                        {globalLearningAction === a.code ? $t('actions.cancel') : $t('learn.learn')}
                      </button>
                      <button class="btn btn-ghost btn-sm" on:click={() => clearGlobalAction(a.code)} disabled={!actionBound[a.code] || globalLearningAction != null} title={$t('pistons.clear_binding')}>×</button>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>

            <!-- Over & feedback: versie, GitHub-feedback en handmatige update-check -->
            <div class="settings-block" class:inst-verborgen={instTabAlg !== 'over' && instTabAlg !== 'alles'}>
              <h3 class="settings-block-title" id="sec-about-title">{$t('about.title')}</h3>
              <p class="settings-hint" style="margin: 0 0 0.5rem;">
                JM-Orgue {appVersion ? $t('about.version').replace('{version}', appVersion) : ''} — {$t('about.copyright')}
              </p>
              <p class="settings-hint" style="margin: 0 0 0.5rem;">{$t('about.eq_presets_license')}</p>
              <p class="settings-hint" style="margin: 0 0 0.5rem;">{$t('about.eq_speakers_license')}</p>
              {#if installatieInfo}
                <!-- Wélke kopie draait hier? Een update schrijft altijd naar de
                     installatiemap; wijst je snelkoppeling naar een andere kopie,
                     dan lijkt het bijwerken te lukken en staat er de volgende
                     keer toch weer het oude versienummer. -->
                <p class="settings-hint" style="margin: 0 0 0.5rem; word-break: break-all;">
                  {$t('about.running_from')} <code>{installatieInfo.pad}</code>
                </p>
                {#if installatieInfo.is_installatie === false}
                  <p class="settings-waarschuwing">
                    {$t('about.not_installed_copy')}
                    {#if installatieInfo.installatie_pad}
                      <br /><code>{installatieInfo.installatie_pad}</code>
                    {/if}
                  </p>
                {/if}
              {/if}
              <div style="display: flex; gap: 0.5rem; flex-wrap: wrap;">
                <button class="btn btn-secondary btn-sm" on:click={() => { fbkOpen = true; fbkStatus = null; }} title={$t('about.send_feedback_title')}>
                  {$t('about.send_feedback')}
                </button>
                <button class="btn btn-ghost btn-sm" on:click={openFeedbackPage} title={$t('about.github_title')}>
                  {$t('about.github')}
                </button>
                <button class="btn btn-ghost btn-sm" on:click={manualUpdateCheck} disabled={manualUpdateResult === 'checking'}>
                  {manualUpdateResult === 'checking' ? $t('update.checking') : $t('update.check')}
                </button>
              </div>
              {#if fbkOpen}
                <div class="fbk-overlay">
                  <div class="fbk-modal">
                    <h3>{$t('about.feedback_modal_title')}</h3>
                    <p class="settings-hint" style="margin: 0 0 0.35rem;">
                      {$t('about.feedback_privacy')}
                    </p>
                    <p class="settings-hint" style="margin: 0 0 0.5rem; font-style: italic;">
                      {$t('about.feedback_hobby')}
                    </p>
                    <textarea rows="6" bind:value={fbkMessage} placeholder={$t('about.feedback_placeholder')} style="width: 100%; resize: vertical;"></textarea>
                    <input type="text" bind:value={fbkEmail} placeholder={$t('about.feedback_email_placeholder')} style="width: 100%; margin-top: 0.4rem;" />
                    <label style="display: flex; align-items: center; gap: 0.4rem; margin-top: 0.45rem; cursor: pointer;">
                      <input type="checkbox" bind:checked={fbkIncludeLog} />
                      <span class="settings-hint" style="margin: 0;">
                        {$t('about.feedback_include_log')}
                      </span>
                    </label>
                    {#if fbkStatus === 'ok'}
                      <p class="settings-hint" style="color: var(--success); margin: 0.4rem 0 0;">{$t('about.feedback_sent')}</p>
                    {:else if fbkStatus === 'error'}
                      <p class="settings-hint" style="color: var(--error, #e66); margin: 0.4rem 0 0;">{$t('about.feedback_failed')}</p>
                    {:else if fbkStatus === 'noendpoint'}
                      <p class="settings-hint" style="color: var(--warning, #db5); margin: 0.4rem 0 0;">{$t('about.feedback_no_endpoint')}</p>
                    {/if}
                    <div style="display: flex; gap: 0.5rem; justify-content: flex-end; margin-top: 0.6rem;">
                      <button class="btn btn-ghost btn-sm" on:click={() => { fbkOpen = false; }}>{$t('actions.close')}</button>
                      <button class="btn btn-primary btn-sm" on:click={fbkSubmit} disabled={!fbkMessage.trim() || fbkStatus === 'sending'}>
                        {fbkStatus === 'sending' ? $t('about.feedback_sending') : $t('about.feedback_send')}
                      </button>
                    </div>
                  </div>
                </div>
              {/if}
              {#if manualUpdateResult === 'uptodate'}
                <p class="settings-hint" style="margin: 0.4rem 0 0;">{$t('update.up_to_date')}</p>
              {:else if manualUpdateResult === 'failed'}
                <p class="settings-hint" style="color: var(--warning, #db5); margin: 0.4rem 0 0;">{$t('update.check_failed')}</p>
              {:else if manualUpdateResult && manualUpdateResult.version}
                <p class="settings-hint" style="margin: 0.4rem 0 0;">
                  {$t('update.new_version_prefix')} <b>{manualUpdateResult.version}</b> {$t('update.new_version_suffix')}
                  {#if manualUpdateResult.update}
                    <button class="btn btn-primary btn-sm" on:click={startManualUpdate} title={$t('update.install_now_title')}>{$t('update.install_now')}</button>
                    <button class="btn btn-ghost btn-sm" on:click={openManualUpdate}>{$t('update.download')}</button>
                  {:else}
                    <button class="btn btn-primary btn-sm" on:click={openManualUpdate}>{$t('update.download')}</button>
                  {/if}
                </p>
                {#if !manualUpdateResult.update && manualUpdateMac}
                  <p class="settings-hint" style="margin: 0.2rem 0 0;">{$t('update.macos_manual')}</p>
                {/if}
              {/if}
            </div>
          </div>

          <!-- Kolom 2: Sfeer & Layout -->
          <div class="instellingen-section" class:inst-verborgen={instTabAlg !== 'weergave' && instTabAlg !== 'alles'}>
            <LayoutSettings />
          </div>
        </div>
      </div>
    {/if}

    <!-- Instelwizard (0.8.90) -->
    {#if wizardOpen && !secondary && !simpleMode}
      <div class="wizard-overlay" role="dialog" aria-modal="true" aria-label={$t('wizard.title')}>
        <div class="wizard">
          <div class="wizard-kop">
            <h3>{$t('wizard.title')}</h3>
            <span class="wizard-teller">{wizardStap + 1} / {WIZARD_STAPPEN}</span>
          </div>
          <div class="wizard-stappen" aria-hidden="true">
            {#each Array(WIZARD_STAPPEN) as _, i}
              <span class="wizard-stip" class:actief={i === wizardStap} class:gedaan={i < wizardStap}></span>
            {/each}
          </div>

          {#if wizardStap === 0}
            <p class="wizard-tekst">{$t('wizard.intro')}</p>
            <ul class="wizard-lijst">
              <li>{$t('wizard.step_keyboards')}</li>
              <li>{$t('wizard.step_swell')}</li>
              <li>{$t('wizard.step_speakers')}</li>
              <li>{$t('wizard.step_headphones')}</li>
            </ul>
            <p class="wizard-hint">{$t('wizard.reopen_hint')}</p>

          {:else if wizardStap === 1}
            <h4>{$t('wizard.step_keyboards')}</h4>
            <p class="wizard-hint">{$t('wizard.step_keyboards_hint')}</p>
            {#if !midiConnected}
              <p class="wizard-waarschuwing">{$t('wizard.midi_not_connected')}</p>
            {/if}
            {#each wizardDivisies as d (d.name)}
              <div class="wizard-rij">
                <span class="wizard-naam">{d.display_name || d.name}</span>
                <span class="wizard-status">{$t('settings.midi_channel')}: {(midiMapByDiv?.[d.name]?.channel != null) ? midiMapByDiv[d.name].channel + 1 : $t('wizard.all_channels')}</span>
                <button class="btn btn-secondary btn-sm" class:learning={learningDivision === d.name}
                        on:click={() => learnChannel(d.name)} disabled={!midiConnected || (learningDivision !== null && learningDivision !== d.name)}>
                  {$t('wizard.learn')}
                </button>
              </div>
            {/each}

          {:else if wizardStap === 2}
            <h4>{$t('wizard.step_swell')}</h4>
            <p class="wizard-hint">{$t('wizard.step_swell_hint')}</p>
            {#if !midiConnected}
              <p class="wizard-waarschuwing">{$t('wizard.midi_not_connected')}</p>
            {/if}
            {#each wizardDivisies.filter(d => d.has_swell) as d (d.name)}
              <div class="wizard-rij">
                <span class="wizard-naam">{d.display_name || d.name}</span>
                <span class="wizard-status">{swellBindings[d.name] ? $t('wizard.learned') : $t('wizard.not_learned')}</span>
                <button class="btn btn-secondary btn-sm" on:click={() => learnSwellPedal(d.name)} disabled={!midiConnected}>{$t('wizard.learn')}</button>
              </div>
            {/each}
            <!-- Zwelkasten per rank uit de akoestische configuratie (0.8.92):
                 een geconverteerde set heeft geen klassieke kast per klavier. -->
            {#each (organInfo?.acoustics?.valid ? organInfo.acoustics.enclosures : []) as enc (enc.id)}
              <div class="wizard-rij">
                <span class="wizard-naam">{enc.name}</span>
                <span class="wizard-status">{swellBindings[enc.swell_name] ? $t('wizard.learned') + ' (CC' + swellBindings[enc.swell_name].cc_num + ')' : $t('wizard.not_learned')}</span>
                <button class="btn btn-secondary btn-sm" class:learning={learningSwellDivision === enc.swell_name}
                        on:click={() => learnSwellPedal(enc.swell_name)} disabled={!midiConnected || learningSwellDivision !== null}>{$t('wizard.learn')}</button>
              </div>
            {/each}
            {#if wizardDivisies.filter(d => d.has_swell).length === 0 && !(organInfo?.acoustics?.valid && organInfo.acoustics.enclosures?.length)}
              <p class="wizard-hint">{$t('wizard.no_swell')}</p>
            {/if}
            <div class="wizard-rij">
              <span class="wizard-naam">{$t('wizard.crescendo')}</span>
              <span class="wizard-status">{crescendoBinding ? $t('wizard.learned') : $t('wizard.not_learned')}</span>
              <button class="btn btn-secondary btn-sm" on:click={learnCrescendoPedal} disabled={!midiConnected}>{$t('wizard.learn')}</button>
            </div>

          {:else if wizardStap === 3 || wizardStap === 4}
            <h4>{wizardStap === 3 ? $t('wizard.step_speakers') : $t('wizard.step_headphones')}</h4>
            <p class="wizard-hint">{$t('wizard.outputs_hint')}</p>
            <!-- Apparaat voor dit profiel (0.8.92): tot nu toe kon de wizard
                 alleen de "huidige uitgang" opslaan, zodat speakers en
                 hoofdtelefoon hetzelfde apparaat kregen. -->
            <p class="wizard-hint">{$t('wizard.outputs_device_hint')}</p>
            <div class="wizard-rij">
              <span class="wizard-naam">{$t('settings.audio_host')}</span>
              <select class="temperament-select" on:change={(e) => dispatch('selectAudioHost', e.target.value)}>
                {#each audioHosts as h}<option value={h} selected={h === selectedAudioHost}>{prettyHost(h, $t)}</option>{/each}
              </select>
            </div>
            <div class="wizard-rij">
              <span class="wizard-naam">{$t('wizard.device')}</span>
              <select class="temperament-select" on:change={(e) => dispatch('selectAudioDevice', e.target.value)}>
                {#each audioDevices as dev}<option value={dev.name} selected={dev.name === selectedAudioDevice}>{deviceLabel(dev.name)}</option>{/each}
              </select>
              <button class="btn btn-secondary btn-sm" on:click={() => dispatch('saveAudioProfile', wizardProfielKind)}>
                {audioProfiles?.[wizardProfielKind] ? $t('wizard.update_profile') : $t('wizard.save_profile')}
              </button>
            </div>
            {#if !audioProfiles?.[wizardProfielKind]}
              <p class="wizard-tekst">{$t('wizard.no_profile')}</p>
            {:else if audioProfiles.active !== wizardProfielKind}
              <p class="wizard-tekst">{audioProfiles[wizardProfielKind].host || '?'} · {audioProfiles[wizardProfielKind].device || $t('settings.default_device')}</p>
              <button class="btn btn-secondary btn-sm" on:click={() => dispatch('switchAudioProfile', wizardProfielKind)}>{$t('wizard.activate_profile')}</button>
            {:else}
              <p class="wizard-tekst">{$t('wizard.profile_active')} — {audioChannelCount}ch</p>
              <!-- Geen functie-aanroep in de markup (isChannelSelected): die
                   ververst niet wanneer divisionOutputChannels wijzigt — de
                   chips bleven daardoor op de oude stand staan. -->
              {#each wizardDivisies as d (d.name)}
                {@const divChannels = Array.isArray(divisionOutputChannels[d.name]) ? divisionOutputChannels[d.name] : []}
                <div class="wizard-rij">
                  <span class="wizard-naam">{d.display_name || d.name}</span>
                  <div class="wizard-chips">
                    {#each Array(audioChannelCount) as _, ch}
                      {@const isOn = divChannels.includes(ch)}
                      <label class="ch-chip" class:on={isOn} title={channelLabel(ch, audioChannelCount)}>
                        <input type="checkbox" checked={isOn} disabled={routingWritePending || audioProfileSwitching} on:change={() => toggleDivisionChannel(d.name, ch)} />
                        <span>{ch + 1}</span>
                      </label>
                    {/each}
                  </div>
                </div>
              {/each}
              <!-- Bijgeluiden en effectregisters (0.8.92): zelfde schakels als
                   onder "Audio-uitgang bijgeluiden". -->
              {#each [
                { kind: 0, show: heeftBlower, label: $t('settings.background_channels_blower') },
                { kind: 1, show: heeftAmbient || (organInfo?.key_click_count || 0) > 0 || heeftRegisterKlikken, label: $t('settings.background_channels_ambient') },
                { kind: 2, show: heeftToys, label: $t('settings.background_channels_toys') },
                { kind: 3, show: heeftTremulantNoise, label: $t('settings.background_channels_tremnoise') },
              ].filter(r => r.show) as row (row.kind)}
                <div class="wizard-rij">
                  <span class="wizard-naam">{row.label}</span>
                  <div class="wizard-chips">
                    {#each Array(audioChannelCount) as _, ch}
                      {@const on = (backgroundChannels[row.kind] || [0, 1]).includes(ch)}
                      <label class="ch-chip" class:on title={channelLabel(ch, audioChannelCount)}>
                        <input type="checkbox" checked={on} on:change={() => toggleBgChannel(row.kind, ch)} />
                        <span>{ch + 1}</span>
                      </label>
                    {/each}
                  </div>
                </div>
              {/each}
            {/if}

          {:else}
            <h4>{$t('wizard.done_title')}</h4>
            <p class="wizard-tekst">{$t('wizard.done_text')}</p>
          {/if}

          <div class="wizard-knoppen">
            <div>
              {#if wizardStap === 0}
                <button class="btn btn-ghost btn-sm" on:click={() => wizardSluit(true)}>{$t('wizard.skip')}</button>
              {:else}
                <button class="btn btn-ghost btn-sm" on:click={() => wizardStap -= 1}>{$t('wizard.back')}</button>
              {/if}
            </div>
            <div>
              <button class="btn btn-ghost btn-sm" on:click={() => wizardSluit(false)}>{$t('wizard.later')}</button>
              {#if wizardStap < WIZARD_STAPPEN - 1}
                <button class="btn btn-primary btn-sm" on:click={() => wizardStap += 1}>{wizardStap === 0 ? $t('wizard.start') : $t('wizard.next')}</button>
              {:else}
                <button class="btn btn-primary btn-sm" on:click={() => wizardSluit(true)}>{$t('wizard.finish')}</button>
              {/if}
            </div>
          </div>
        </div>
      </div>
    {/if}

  <!-- Coupler MIDI context menu -->
  {#if !simpleMode && couplerContextMenu}
    <div class="coupler-context-menu" style="left: {couplerContextMenu.x}px; top: {couplerContextMenu.y}px;">
      <button on:click={() => learnCouplerMidi(couplerContextMenu.action)}>
        {$t('midi.learn_title')} ({couplerMidiBindings[couplerContextMenu.action] || 0}/4)
      </button>
      {#if couplerMidiBindings[couplerContextMenu.action] > 0}
        <button on:click={() => clearCouplerMidi(couplerContextMenu.action)}>
          {$t('midi.learn_clear')}
        </button>
      {/if}
    </div>
  {/if}

  <!-- Stop MIDI context menu -->
  {#if !simpleMode && stopContextMenu}
    <div class="coupler-context-menu" style="left: {stopContextMenu.x}px; top: {stopContextMenu.y}px;">
      <button on:click={() => learnStopMidi(stopContextMenu.action)}>
        {$t('midi.learn_title')} ({stopMidiBindings[stopContextMenu.action] || 0}/4)
      </button>
      {#if stopMidiBindings[stopContextMenu.action] > 0}
        <button on:click={() => clearStopMidi(stopContextMenu.action)}>
          {$t('midi.learn_clear')}
        </button>
      {/if}
    </div>
  {/if}

  {:else}
    <div class="empty-state fade-in">
      <div class="empty-state-icon">
        <svg width="64" height="64" viewBox="0 0 36 36" fill="none">
          <rect x="4" y="6" width="5" height="26" rx="1.5" fill="currentColor" opacity="0.2"/>
          <rect x="11" y="10" width="5" height="22" rx="1.5" fill="currentColor" opacity="0.3"/>
          <rect x="18" y="4" width="5" height="28" rx="1.5" fill="currentColor" opacity="0.4"/>
          <rect x="25" y="8" width="5" height="24" rx="1.5" fill="currentColor" opacity="0.3"/>
        </svg>
      </div>
      <h2 class="empty-state-title">{$t('status.no_organ_loaded')}</h2>
      <p class="empty-state-text">{$t('register_panel.select_from_library')}</p>
      <button class="btn btn-primary" on:click={() => showOrganBrowser = true}>
        {$t('library.open_button')}
      </button>
    </div>
  {/if}

{#if pedalLearnModal}
  <div class="kb-learn-overlay">
    <div class="kb-learn-modal">
      <h3>{pedalLearnModal.kind === 'zwel' ? $t('learn.swell_pedal_title').replace('{name}', pedalLearnModal.division) : $t('learn.crescendo_title')}</h3>
      {#if pedalLearnModal.step === 1}
        <div class="kb-learn-step kb-learn-wait">
          <span class="learning-indicator"></span>
          {$t('learn.pedal_low_prompt')}
        </div>
      {:else if pedalLearnModal.step === 2}
        <div class="kb-learn-step kb-learn-ok">
          &#10004; {$t('learn.pedal_low_detected').replace('{cc}', pedalLearnModal.first.cc).replace('{channel}', pedalLearnModal.first.channel + 1).replace('{value}', pedalLearnModal.first.value)}
        </div>
        <div class="kb-learn-step kb-learn-wait">
          <span class="learning-indicator"></span>
          {$t('learn.pedal_high_prompt')}
        </div>
      {:else if pedalLearnModal.step === 'klaar'}
        <div class="kb-learn-step kb-learn-ok">&#10004; {$t('learn.pedal_learned')} {pedalLearnModal.msg}</div>
      {:else}
        <div class="kb-learn-step kb-learn-fout">&#10006; {pedalLearnModal.msg}</div>
      {/if}
      <div class="kb-learn-knoppen">
        {#if pedalLearnModal.step === 'fout'}
          <button class="btn btn-secondary btn-sm" on:click={async () => { const k = pedalLearnModal.kind; const d = pedalLearnModal.division; pedalLearnModal = null; await cancelPedalLearn(); learnPedalFlow(k, d); }}>{$t('learn.retry')}</button>
        {/if}
        <button class="btn btn-ghost btn-sm" on:click={() => { const klaar = pedalLearnModal.step === 'klaar'; pedalLearnModal = null; if (!klaar) cancelPedalLearn(); }}>
          {pedalLearnModal.step === 'klaar' ? $t('actions.close') : $t('actions.cancel')}
        </button>
      </div>
    </div>
  </div>
{/if}
{#if kbLearnModal}
  <div class="kb-learn-overlay">
    <div class="kb-learn-modal">
      <h3>{$t('learn.keyboard_title').replace('{name}', kbLearnModal.division)}</h3>
      {#if kbLearnModal.step === 1}
        <div class="kb-learn-step kb-learn-wait">
          <span class="learning-indicator"></span>
          {$t('learn.key_low_prompt')}
        </div>
      {:else if kbLearnModal.step === 2}
        <div class="kb-learn-step kb-learn-ok">
          ✔ {$t('learn.key_low_detected')} <strong>{noteName(kbLearnModal.first.note)}</strong> {$t('learn.key_midi_channel').replace('{channel}', kbLearnModal.first.channel + 1)}
        </div>
        <div class="kb-learn-step kb-learn-wait">
          <span class="learning-indicator"></span>
          {$t('learn.key_high_prompt')}
        </div>
      {:else if kbLearnModal.step === 'klaar'}
        <div class="kb-learn-step kb-learn-ok">✔ {$t('learn.keyboard_learned')} {kbLearnModal.msg}</div>
      {:else}
        <div class="kb-learn-step kb-learn-fout">✖ {kbLearnModal.msg}</div>
      {/if}
      <div class="kb-learn-knoppen">
        {#if kbLearnModal.step === 'fout'}
          <button class="btn btn-secondary btn-sm" on:click={() => { const d = kbLearnModal.division; closeKbLearn(); learnChannel(d); }}>{$t('learn.retry')}</button>
        {/if}
        <button class="btn btn-ghost btn-sm" on:click={closeKbLearn}>
          {kbLearnModal.step === 'klaar' ? $t('actions.close') : $t('actions.cancel')}
        </button>
      </div>
    </div>
  </div>
{/if}
</main>
