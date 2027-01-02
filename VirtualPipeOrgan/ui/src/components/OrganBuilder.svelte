<script>
  // Functies in de opmaak krijgen de toestand die ze lezen als extra argument mee: Svelte ziet anders niet dat het
  // blok opnieuw getekend moet worden (testscripts/check_svelte_afhankelijkheden.mjs bewaakt dit).
  import { createEventDispatcher, onDestroy, onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { confirm } from '@tauri-apps/plugin-dialog';
  import { t, tx, vul } from '../lib/i18n.js';
  import { vertaalBron } from '../lib/bronMelding.js';
  import ProjectWindControls from './ProjectWindControls.svelte';
  import { newOrganProject, cloneOrganProject, chooseProjectStop, moveProjectStop, withStoredStopOrder, storedStopOrder, withoutProjectSource,
    addProjectDivision, organProjectError, sameOrganProjectPath, ORGAN_PROJECT_MAX_SOURCES,
    organProjectSourceLabel, zwelkastStand, galmStand, galmVoorStand, galmUitSeconden } from '../lib/organProject.js';

  export let organInfo = null;
  const dispatch = createEventDispatcher();
  // Beginnamen in de taal van de gebruiker; daarna zijn het gewoon namen van het project.
  const nieuwProject = () => newOrganProject(undefined, {
    orgel: tx('organ_builder.default_name'), pedaal: tx('organ_builder.default_pedal'), manuaal: tx('organ_builder.default_manual') });
  let project = nieuwProject();
  let projectPath = '';
  let catalogs = {};
  let sourceErrors = {};
  let baselineProject = cloneOrganProject(project);
  let baselineCatalogs = {};
  let baselinePath = '';
  let baseline = JSON.stringify(project);
  let busy = false;
  $: locked = busy || !!pendingAction;
  let error = '';
  let message = '';
  let query = '';
  let activeSource = null;
  let pendingAction = null;
  let pendingRoot = '';
  let alive = true;
  let showSelected = false;
  $: sourceSlots = Array.from({ length: Math.min(ORGAN_PROJECT_MAX_SOURCES, project.sources.length + 1) }, (_, index) => index);
  $: dirty = JSON.stringify(project) !== baseline;
  $: dispatch('dirty', dirty);
  $: dispatch('saving', busy);
  $: validationError = organProjectError(project, catalogs);
  $: currentSource = project.sources.find(source => source.id === activeSource) || project.sources[0];
  $: currentCatalog = currentSource ? catalogs[currentSource.id] : null;
  $: visibleStops = (currentCatalog?.stops || []).filter(stop =>
    `${stop.name} ${stop.manual_name}`.toLocaleLowerCase().includes(query.toLocaleLowerCase()) &&
    (!showSelected || project.stops.some(selected => selected.source_id === currentSource?.id && selected.source_stop_id === stop.id)));
  $: loaded = !!projectPath && sameOrganProjectPath(organInfo?.id, projectPath);
  $: selectedSources = project.sources.filter(source => project.stops.some(stop => stop.source_id === source.id)).length;

  onDestroy(() => { alive = false; stopDragEnd(); });
  onMount(() => {
    if (typeof organInfo?.id === 'string' && organInfo.id.toLocaleLowerCase().endsWith('.jmorgan')) openProject(organInfo.id);
  });
  // De eigen controles geven een sleutel, de Rust-kant Nederlandse tekst.
  const describeError = e => { const s = String(e?.message || e); return s.startsWith('organ_builder.') ? tx(s) : vertaalBron(s, tx); };
  const selectedStop = (sourceId, stopId) => project.stops.find(stop => stop.source_id === sourceId && stop.source_stop_id === stopId);
  const catalogStop = selected => catalogs[selected.source_id]?.stops.find(stop => stop.id === selected.source_stop_id);
  const sourceName = id => catalogs[id]?.name || tx('organ_builder.source_fallback');
  const shortPath = path => String(path || '').split(/[\\/]/).pop();
  const countSourceStops = id => project.stops.filter(stop => stop.source_id === id).length;
  const perspectives = catalog => [...new Set((catalog?.stops || []).flatMap(stop => stop.perspectives || []))];

  function changed() { project = { ...project }; error = ''; message = ''; }
  function editProject(patch) { project = { ...project, ...patch }; error = ''; message = ''; }
  function editSource(id, patch) { project = { ...project, sources: project.sources.map(source => source.id === id ? { ...source, ...patch } : source) }; error = ''; message = ''; }
  function editStop(id, patch) { project = { ...project, stops: project.stops.map(stop => stop.id === id ? { ...stop, ...patch } : stop) }; error = ''; message = ''; }
  function editDivision(id, patch) { project = { ...project, divisions: project.divisions.map(division => division.id === id ? { ...division, ...patch } : division) }; error = ''; message = ''; }
  // Registervolgorde. Eigen pointer-slepen, net als in Instellingen: HTML5-slepen werkt niet in WebView2.
  let reordered = false;
  let stopDrag = null; // { id, divisionId, overId }
  const stopOrderKey = path => `jm-orgue-stop-order-${path}`;
  function readStopOrder(path) {
    try { return JSON.parse(localStorage.getItem(stopOrderKey(path))); } catch (e) { return null; }
  }
  function writeStopOrder(path) {
    try {
      const order = readStopOrder(path);
      // Nooit gesorteerd: laat de sleutel weg, dan kan de volgorde uit het instellingenbestand nog worden overgenomen.
      if (order || reordered) localStorage.setItem(stopOrderKey(path), JSON.stringify(storedStopOrder(project, order)));
    } catch (e) { console.warn('registervolgorde bewaren:', e); }
    reordered = false;
  }
  function moveStop(id, targetId) {
    if (locked || targetId == null) return;
    const next = moveProjectStop(project, id, targetId);
    if (next === project) return;
    project = next; reordered = true; error = ''; message = '';
  }
  async function stepStop(event, id, targetId) {
    const button = event.currentTarget;
    moveStop(id, targetId);
    await tick();
    // Het verplaatsen van de rij haalt de focus weg; zo kun je met het toetsenbord doorgaan.
    (button.disabled ? button.parentElement?.querySelector('.step-stop:not(:disabled)') : button)?.focus();
  }
  function stopDragStart(event, stop) {
    if (locked || event.button !== 0) return;
    event.preventDefault();
    stopDragEnd();
    stopDrag = { id: stop.id, divisionId: stop.division_id, overId: null };
    window.addEventListener('pointermove', stopDragMove);
    window.addEventListener('pointerup', stopDragEnd);
    window.addEventListener('pointercancel', stopDragEnd);
  }
  function stopDragMove(event) {
    if (!stopDrag) return;
    const row = document.elementFromPoint(event.clientX, event.clientY)?.closest?.('[data-project-stop]');
    const over = row && project.stops.find(stop => stop.id === Number(row.dataset.projectStop));
    stopDrag = { ...stopDrag, overId: over && over.division_id === stopDrag.divisionId && over.id !== stopDrag.id ? over.id : null };
  }
  function stopDragEnd(event) {
    window.removeEventListener('pointermove', stopDragMove);
    window.removeEventListener('pointerup', stopDragEnd);
    window.removeEventListener('pointercancel', stopDragEnd);
    const drag = stopDrag;
    stopDrag = null;
    if (drag && event?.type === 'pointerup') moveStop(drag.id, drag.overId);
  }
  function requestAction(action, text = tx('organ_builder.discard_question')) {
    if (busy) return;
    if (dirty) pendingAction = { action, text };
    else action();
  }
  function confirmAction() { const action = pendingAction?.action; pendingAction = null; action?.(); }
  export function resetDraft() {
    if (busy) return;
    project = cloneOrganProject(baselineProject); catalogs = cloneOrganProject(baselineCatalogs);
    projectPath = baselinePath; sourceErrors = {}; error = ''; message = ''; pendingAction = null;
    activeSource = project.sources[0]?.id || null; pendingRoot = ''; reordered = false;
  }
  function makeNew() {
    project = nieuwProject(); projectPath = ''; catalogs = {}; sourceErrors = {};
    baselineProject = cloneOrganProject(project); baselineCatalogs = {}; baselinePath = '';
    baseline = JSON.stringify(project); activeSource = null; error = ''; message = ''; query = ''; pendingRoot = ''; reordered = false;
  }
  async function saveDiagnostic(reason) {
    try {
      const { save } = await import('@tauri-apps/plugin-dialog');
      const path = await save({ defaultPath: 'JM-Orgue-orgelbouwer-log.txt', filters: [{ name: tx('organ_builder.text_file'), extensions: ['txt'] }] });
      if (path) await invoke('save_text_file', { path, text: ['JM-Orgue · ' + tx('organ_builder.title'), new Date().toISOString(), reason].join('\n') });
    } catch (e) { error = describeError(e) + ' — ' + reason; }
  }

  async function inspect(path, packageRoot = null) {
    return invoke('inspect_organ_project_source', { path, packageRoot: packageRoot || null });
  }
  async function chooseSource(index) {
    if (busy) return;
    if (!project.sources[index] && project.sources.length >= ORGAN_PROJECT_MAX_SOURCES) {
      error = tx('organ_builder.err.max_sources'); return;
    }
    error = ''; message = '';
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const path = await open({ title: vul(tx('organ_builder.pick_source_title'), { n: index + 1 }), multiple: false,
        filters: [{ name: tx('organ_builder.definitions_filter'), extensions: ['organ', 'Organ_Hauptwerk_xml', 'CustomOrgan_Hauptwerk_xml', 'xml'] }] });
      if (!path || !alive) return;
      const existing = project.sources[index];
      if (project.sources.some((source, sourceIndex) => sourceIndex !== index && sameOrganProjectPath(source.path, path))) {
        error = tx('organ_builder.already_chosen'); return;
      }
      busy = true;
      const packageRoot = existing && sameOrganProjectPath(existing.path, String(path))
        ? existing.package_root : (!existing && pendingRoot) || null;
      const catalog = await inspect(String(path), packageRoot);
      if (!alive) return;
      const same = existing && existing.fingerprint === catalog.fingerprint;
      const apply = () => {
        if (existing && !same) {
          project = withoutProjectSource(project, existing.id);
          delete catalogs[existing.id]; delete sourceErrors[existing.id];
        }
        const source = same ? { ...existing, path: catalog.path, package_root: packageRoot, resources: [] } : {
          id: globalThis.crypto.randomUUID(), path: catalog.path, fingerprint: catalog.fingerprint,
          package_root: packageRoot, reference_a4_hz: 440, tuning_policy: 'auto', tuning_cents: 0,
          perspective: null, resources: [],
        };
        const nextSources = [...project.sources];
        if (existing && same) nextSources[index] = source;
        else nextSources.splice(index, 0, source);
        project = { ...project, sources: nextSources };
        catalogs = { ...catalogs, [source.id]: catalog };
        sourceErrors = { ...sourceErrors, [source.id]: '' };
        if (!existing) pendingRoot = '';
        activeSource = source.id; error = ''; message = '';
      };
      if (same && existing.resources?.length) {
        pendingAction = { action: apply, text: tx('organ_builder.relink_question') };
      } else if (existing && !same && countSourceStops(existing.id)) {
        pendingAction = { action: apply, text: tx('organ_builder.other_source_question') };
      } else apply();
    } catch (e) { if (alive) error = describeError(e); }
    finally { if (alive) busy = false; }
  }
  // Eén galm over het hele orgel: een impulsrespons (WAV), bewaard in het project.
  async function chooseRoom() {
    if (busy) return;
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const path = await open({ title: tx('organ_builder.pick_ir_title'), multiple: false, filters: [{ name: tx('organ_builder.wav_file'), extensions: ['wav'] }] });
      if (path && alive) editProject({ room: { ir_path: String(path), mix: project.room?.mix ?? 30 } });
    } catch (e) { if (alive) error = describeError(e); }
  }
  async function choosePackageRoot(index) {
    if (busy) return;
    try {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const folder = await open({ title: tx('organ_builder.pick_package_title'), directory: true });
      if (!folder || !alive) return;
      const source = project.sources[index];
      if (!source) { pendingRoot = String(folder); return; }
      busy = true; error = '';
      const catalog = await inspect(source.path, String(folder));
      if (!alive) return;
      const apply = () => {
        catalogs = { ...catalogs, [source.id]: catalog };
        editSource(source.id, { package_root: String(folder), resources: [] });
        sourceErrors = { ...sourceErrors, [source.id]: '' };
      };
      if (source.resources?.length) pendingAction = { action: apply, text: tx('organ_builder.package_question') };
      else apply();
    } catch (e) { if (alive) error = describeError(e); }
    finally { if (alive) busy = false; }
  }
  async function refreshSource(source) {
    if (busy) return;
    busy = true; error = '';
    try {
      const catalog = await inspect(source.path, source.package_root);
      if (!alive) return;
      catalogs = { ...catalogs, [source.id]: catalog };
      sourceErrors = { ...sourceErrors, [source.id]: source.fingerprint !== catalog.fingerprint ? tx('organ_builder.source_changed') : '' };
    } catch (e) { if (alive) sourceErrors = { ...sourceErrors, [source.id]: describeError(e) }; }
    finally { if (alive) busy = false; }
  }
  async function openProject(existingPath = null) {
    if (busy) return;
    error = ''; message = '';
    try {
      let path = typeof existingPath === 'string' ? existingPath : null;
      if (!path) {
        const { open } = await import('@tauri-apps/plugin-dialog');
        path = await open({ title: tx('organ_builder.open_title'), multiple: false, filters: [{ name: tx('organ_builder.project_filter'), extensions: ['jmorgan'] }] });
      }
      if (!path || !alive) return;
      busy = true;
      const result = await invoke('read_organ_project', { path: String(path) });
      if (!Array.isArray(result?.sources) || result.sources.length < 1 || result.sources.length > ORGAN_PROJECT_MAX_SOURCES) {
        throw new Error('organ_builder.err.file_sources');
      }
      const nextCatalogs = {}, nextErrors = {};
      for (const source of result.sources) {
        try {
          const catalog = await inspect(source.path, source.package_root);
          nextCatalogs[source.id] = catalog;
          if (source.fingerprint !== catalog.fingerprint) nextErrors[source.id] = tx('organ_builder.source_changed');
        } catch (e) { nextErrors[source.id] = describeError(e); }
      }
      if (!alive) return;
      project = withStoredStopOrder(result, readStopOrder(String(path))); reordered = false; projectPath = String(path); catalogs = nextCatalogs; sourceErrors = nextErrors;
      baselineProject = cloneOrganProject(project); baselineCatalogs = cloneOrganProject(catalogs); baselinePath = projectPath;
      baseline = JSON.stringify(project); activeSource = project.sources[0]?.id || null; query = ''; pendingRoot = '';
      message = tx('organ_builder.opened');
    } catch (e) { if (alive) error = describeError(e); }
    finally { if (alive) busy = false; }
  }
  export async function allowModeChange() {
    if (locked) return false;
    if (!dirty) return true;
    if (!(await confirm(tx('interface_mode.save_prompt'), { title: tx('nav.organ_builder'),
      okLabel: tx('interface_mode.save_switch'), cancelLabel: tx('interface_mode.stay') }))) return false;
    return (await saveProject()) === true;
  }
  async function saveProject(andLoad = false, saveAs = false) {
    if (busy) return;
    error = ''; message = '';
    const invalid = organProjectError(project, catalogs);
    if (invalid || Object.values(sourceErrors).some(Boolean)) { error = tx(invalid || 'organ_builder.solve_sources'); return; }
    try {
      let path = saveAs ? '' : projectPath;
      if (!path) {
        const { save } = await import('@tauri-apps/plugin-dialog');
        path = await save({ title: tx('organ_builder.save_title'), defaultPath: `${project.name.trim().replace(/[<>:"/\\|?*]/g, '_') || tx('organ_builder.default_name')}.jmorgan`,
          filters: [{ name: tx('organ_builder.project_filter'), extensions: ['jmorgan'] }] });
      }
      if (!path || !alive) return;
      busy = true;
      const saved = await invoke('save_organ_project', { path: String(path), project: cloneOrganProject(project) });
      if (!alive) return;
      project = saved; projectPath = String(path); baselineProject = cloneOrganProject(project);
      baselineCatalogs = cloneOrganProject(catalogs); baselinePath = projectPath; baseline = JSON.stringify(project);
      writeStopOrder(projectPath);
      message = tx('organ_builder.saved_message');
      if (andLoad) {
        busy = false;
        await tick();
        if (alive) dispatch('load', { path: projectPath });
      }
      return true;
    } catch (e) { if (alive) error = describeError(e); }
    finally { if (alive) busy = false; }
  }
  function toggle(sourceId, stop, checked) {
    try {
      const originalDivision = project.divisions.find(division => division.pedal === /pedal|pedaal/i.test(stop.manual_name));
      project = chooseProjectStop(project, sourceId, stop.id, checked, originalDivision?.id);
      error = ''; message = '';
    } catch (e) { error = describeError(e); }
  }
  // Meerdere registers tegelijk aan- of uitvinken: alle zichtbare, of een reeks met Shift.
  function setStops(stops, checked) {
    if (!currentSource) return;
    try {
      let next = project;
      for (const stop of stops) next = chooseProjectStop(next, currentSource.id, stop.id, checked,
        project.divisions.find(division => division.pedal === /pedal|pedaal/i.test(stop.manual_name))?.id);
      project = next; error = ''; message = '';
    } catch (e) { error = describeError(e); }
  }
  function selectVisible() { setStops(visibleStops, true); }
  function clearVisible() { setStops(visibleStops, false); }
  let lastStopId = null, shiftDown = false;
  function toggleRow(stop, checked) {
    const from = visibleStops.findIndex(item => item.id === lastStopId), to = visibleStops.findIndex(item => item.id === stop.id);
    if (shiftDown && from >= 0 && to >= 0 && from !== to) setStops(visibleStops.slice(Math.min(from, to), Math.max(from, to) + 1), checked);
    else toggle(currentSource.id, stop, checked);
    lastStopId = stop.id;
  }
  function removeSource(source) {
    pendingAction = { action: () => {
      project = withoutProjectSource(project, source.id);
      const { [source.id]: removedCatalog, ...remainingCatalogs } = catalogs;
      const { [source.id]: removedError, ...remainingErrors } = sourceErrors;
      catalogs = remainingCatalogs; sourceErrors = remainingErrors;
      if (activeSource === source.id) activeSource = project.sources[0]?.id || null;
      error = ''; message = '';
    }, text: vul(tx('organ_builder.remove_source_question'), { naam: sourceName(source.id), n: countSourceStops(source.id) }) };
  }
  function addDivision() { if (project.divisions.length < 8) { project = addProjectDivision(project, tx('organ_builder.default_manual')); error = ''; message = ''; } }
  function removeDivision(id) {
    if (project.stops.some(stop => stop.division_id === id) || project.divisions.length <= 1) return;
    project = { ...project, divisions: project.divisions.filter(division => division.id !== id) }; error = ''; message = '';
  }
</script>

<section class="organ-builder" data-testid="organ-builder" aria-label={$t('organ_builder.title')}>
  <header class="project-heading">
    <div><span class="eyebrow">{$t('organ_builder.eyebrow')}</span><h1>{$t('organ_builder.title')}</h1><p>{$t('organ_builder.intro')}</p></div>
    <div class="project-tally"><strong>{project.stops.length}</strong><span>{vul($t('organ_builder.tally'), { n: selectedSources })}</span></div>
  </header>

  <div class="project-toolbar">
    <button type="button" class="btn btn-secondary btn-sm" disabled={locked} on:click={() => requestAction(makeNew)}>{$t('organ_builder.new')}</button>
    <button type="button" class="btn btn-secondary btn-sm" disabled={locked} on:click={() => requestAction(openProject)}>{$t('organ_builder.open')}</button>
    <span class:dirty class="draft-state">{busy ? $t('organ_builder.state_busy') : dirty ? $t('organ_builder.state_dirty') : projectPath ? $t('organ_builder.state_saved') : $t('organ_builder.state_new')}</span>
    <div class="toolbar-actions">
      <button type="button" class="btn btn-secondary btn-sm" disabled={locked || !dirty} on:click={resetDraft}>{$t('organ_builder.revert')}</button>
      <button type="button" class="btn btn-secondary btn-sm" disabled={locked || !!validationError || Object.values(sourceErrors).some(Boolean)} on:click={() => saveProject(false, true)}>{$t('organ_builder.save_as')}</button>
      <button type="button" class="btn btn-secondary btn-sm" data-testid="organ-project-save" disabled={locked || !!validationError || Object.values(sourceErrors).some(Boolean)} on:click={() => saveProject()}>{$t('organ_builder.save')}</button>
      <button type="button" class="btn btn-primary btn-sm" data-testid="organ-project-load" disabled={locked || !!validationError || Object.values(sourceErrors).some(Boolean)} on:click={() => saveProject(true)}>{$t('organ_builder.save_load')}</button>
    </div>
  </div>

  {#if pendingAction}<div class="notice warning" role="alert"><span>{pendingAction.text}</span><div><button type="button" class="btn btn-secondary btn-sm" on:click={() => pendingAction = null}>{$t('organ_builder.cancel')}</button><button type="button" class="btn btn-primary btn-sm" on:click={confirmAction}>{$t('organ_builder.continue')}</button></div></div>{/if}
  {#if error}<div class="notice error" role="alert">{error} <button type="button" on:click={() => saveDiagnostic(error)}>{$t('organ_builder.save_log')}</button></div>{/if}
  {#if message}<div class="notice success" role="status">{message}</div>{/if}

  <div class="project-settings">
    <label class="project-name">{$t('organ_builder.name')}<input value={project.name} maxlength="120" disabled={locked} on:input={e => editProject({ name: e.target.value })} data-testid="organ-project-name"></label>
    <label>{$t('organ_builder.concert_pitch')}<input type="number" value={project.target_a4_hz} min="300" max="550" step="0.1" disabled={locked} on:input={e => editProject({ target_a4_hz: Number(e.target.value) })}><span class="field-hint">{$t('organ_builder.concert_pitch_hint')}</span></label>
    {#if loaded && !dirty}<button type="button" class="btn btn-primary btn-sm console-link" disabled={locked} on:click={() => dispatch('console')}>{$t('organ_builder.to_console')}</button>{/if}
  </div>

  <div class="sources-heading"><div><h2>{$t('organ_builder.samplesets')}</h2><span class="field-hint">{vul($t('organ_builder.sources_hint'), { n: project.sources.length, max: ORGAN_PROJECT_MAX_SOURCES })}</span></div><button type="button" class="btn btn-secondary btn-sm" disabled={locked || project.sources.length >= ORGAN_PROJECT_MAX_SOURCES} on:click={() => chooseSource(project.sources.length)}>{$t('organ_builder.add_source')}</button></div>
  <div class="sources">
    {#each sourceSlots as index}
      {@const source = project.sources[index]}
      {@const catalog = source ? catalogs[source.id] : null}
      <article class="source-card" class:empty={!source} data-testid={`organ-project-source-${index + 1}`}>
        <div class="source-top"><span class="source-letter">{organProjectSourceLabel(index)}</span><div><span class="eyebrow">{vul($t('organ_builder.source_n'), { n: index + 1 })}</span><h2>{catalog?.name || (source ? shortPath(source.path) : $t('organ_builder.add_sampleset'))}</h2></div>{#if source}<span class="source-count">{vul($t('organ_builder.chosen'), { n: countSourceStops(source.id, project) })}</span>{/if}</div>
        {#if source}<p class="source-path" title={source.path}>{source.path}</p>{:else}<p class="empty-description">{$t('organ_builder.empty_source')}</p>{/if}
        <div class="source-buttons"><button type="button" class="btn btn-secondary btn-sm" disabled={locked} on:click={() => chooseSource(index)}>{source ? $t('organ_builder.other_definition') : $t('organ_builder.choose_definition')}</button><button type="button" class="btn btn-ghost btn-sm" disabled={locked} on:click={() => choosePackageRoot(index)}>{$t('organ_builder.package_folder')}</button>{#if source}<button type="button" class="btn btn-ghost btn-sm" disabled={locked} on:click={() => refreshSource(source)}>{$t('organ_builder.check')}</button><button type="button" class="btn btn-ghost btn-sm remove" aria-label={vul($t('organ_builder.remove_source'), { n: index + 1 })} disabled={locked} on:click={() => removeSource(source)}>×</button>{/if}</div>
        {#if !source && pendingRoot}<p class="field-hint source-path">{vul($t('organ_builder.package_folder_is'), { pad: pendingRoot })}</p>{/if}
        {#if source}
          <div class="source-tuning">
            <label>{$t('organ_builder.tuning')}<select aria-label={$t('organ_builder.tuning')} value={source.tuning_policy} disabled={locked} on:change={e => editSource(source.id, { tuning_policy: e.target.value })}><option value="auto">{$t('organ_builder.tuning_auto')}</option><option value="normalize" disabled={catalog?.supports_original_pitch === false}>{$t('organ_builder.tuning_normalize')}</option><option value="original" disabled={catalog?.supports_original_pitch === false}>{$t('organ_builder.tuning_original')}</option></select></label>
            <label>{$t('organ_builder.recorded_a')}<input type="number" min="300" max="550" step="0.1" value={source.reference_a4_hz} disabled={locked || source.tuning_policy !== 'normalize'} on:input={e => editSource(source.id, { reference_a4_hz: Number(e.target.value) })}></label>
            <label>{$t('organ_builder.extra_cents')}<input type="number" min="-1200" max="1200" step="0.1" value={source.tuning_cents} disabled={locked} on:input={e => editSource(source.id, { tuning_cents: Number(e.target.value) })}></label>
            <label title={$t('organ_builder.volume_hint')}>{$t('organ_builder.volume')}<input type="number" aria-label={$t('organ_builder.volume_aria')} min="-40" max="20" step="0.5" value={source.gain_db ?? 0} disabled={locked} on:input={e => editSource(source.id, { gain_db: Number(e.target.value) })}></label>
          </div>
          <p class="field-hint tuning-hint">{source.tuning_policy === 'auto' ? $t('organ_builder.tuning_auto_hint') : source.tuning_policy === 'normalize' ? $t('organ_builder.tuning_normalize_hint') : $t('organ_builder.tuning_original_hint')}</p>
          <div class="source-room">
            <label title={$t('organ_builder.recorded_reverb_hint')}>{$t('organ_builder.recorded_reverb')}<select aria-label={$t('organ_builder.recorded_reverb_aria')} value={galmStand(source)} disabled={locked} on:change={e => editSource(source.id, { tail_ms: galmVoorStand(e.target.value) })}><option value="keep">{$t('organ_builder.reverb_keep')}</option><option value="short">{$t('organ_builder.reverb_short')}</option><option value="dry">{$t('organ_builder.reverb_dry')}</option></select></label>
            {#if galmStand(source) === 'short'}<label>{$t('organ_builder.reverb_seconds')}<input type="number" aria-label={$t('organ_builder.reverb_seconds_aria')} min="0.3" max="8" step="0.1" value={source.tail_ms / 1000} disabled={locked} on:change={e => { const ms = galmUitSeconden(e.target.value); e.target.value = ms / 1000; editSource(source.id, { tail_ms: ms }); }}></label>{/if}
          </div>
          {#if galmStand(source) !== 'keep'}<p class="field-hint tuning-hint">{$t('organ_builder.reverb_hint')}</p>{/if}
          <div class="source-room">
            <label title={$t('organ_builder.swell_title')}>{$t('organ_builder.swell')}<select aria-label={$t('organ_builder.swell_aria')} value={zwelkastStand(source, catalog)} disabled={locked || catalog?.rank_enclosures === 0} on:change={e => editSource(source.id, { swell: e.target.value })}><option value="set">{$t('organ_builder.swell_set')}</option><option value="jm">{$t('organ_builder.swell_jm')}</option></select></label>
          </div>
          <p class="field-hint tuning-hint">{catalog?.rank_enclosures === 0 ? $t('organ_builder.swell_none_hint') : zwelkastStand(source, catalog) === 'jm' ? $t('organ_builder.swell_jm_hint') : $t('organ_builder.swell_set_hint')}</p>
          {#if perspectives(catalog).length}<label class="perspective">{$t('organ_builder.position')}<select value={source.perspective || ''} disabled={locked} on:change={e => editSource(source.id, { perspective: e.target.value || null })}><option value="">{$t('organ_builder.position_default')}</option>{#each perspectives(catalog) as perspective}<option value={perspective}>{perspective}</option>{/each}</select></label>{/if}
          {#if sourceErrors[source.id]}<div class="source-error" role="alert">{sourceErrors[source.id]} <button type="button" on:click={() => saveDiagnostic(sourceErrors[source.id])}>{$t('organ_builder.save_log')}</button></div>{/if}
          {#if catalog?.warnings?.length}<details class="source-warnings"><summary>{catalog.warnings.length === 1 ? $t('organ_builder.warnings_one') : vul($t('organ_builder.warnings_many'), { n: catalog.warnings.length })}</summary><ul>{#each catalog.warnings as warning}<li>{vertaalBron(warning, $t)}</li>{/each}</ul></details>{/if}
        {/if}
      </article>
    {/each}
  </div>

  <div class="acoustics-note"><span aria-hidden="true">◌</span><p><strong>{$t('organ_builder.room_tip_title')}</strong> <span>{$t('organ_builder.room_tip')}</span></p></div>

  <div class="room-card" data-testid="organ-project-room">
    <div class="room-title"><h2>{$t('organ_builder.room_title')}</h2><span class="field-hint">{project.room ? $t('organ_builder.room_set_hint') : $t('organ_builder.room_none_hint')}</span></div>
    {#if project.room}
      <span class="room-name" title={project.room.ir_path}>{shortPath(project.room.ir_path)}</span>
      <label class="room-mix">{vul($t('organ_builder.room_mix'), { n: Math.round(project.room.mix) })}<input type="range" aria-label={$t('organ_builder.room_mix_aria')} min="0" max="100" step="1" value={project.room.mix} disabled={locked} on:input={e => editProject({ room: { ...project.room, mix: Number(e.target.value) } })}></label>
    {/if}
    <button type="button" class="btn btn-secondary btn-sm" disabled={locked} on:click={chooseRoom}>{project.room ? $t('organ_builder.other_room') : $t('organ_builder.choose_room')}</button>
    {#if project.room}<button type="button" class="btn btn-ghost btn-sm" disabled={locked} on:click={() => editProject({ room: null })}>{$t('organ_builder.remove')}</button>{/if}
  </div>

  {#if loaded}<ProjectWindControls organId={organInfo.id}
    sourceNames={Object.fromEntries(project.sources.map((source, index) => [source.id, `${organProjectSourceLabel(index)} · ${sourceName(source.id, catalogs)}`]))}
    stopNames={Object.fromEntries((organInfo.divisions || []).flatMap(division => division.stops.map(stop => [stop.internal_stop_id, stop.name])))} />{/if}

  <div class="project-workspace">
    <section class="register-panel">
      <div class="panel-heading"><div><span class="eyebrow">{$t('organ_builder.step1')}</span><h2>{$t('organ_builder.source_stops')}</h2></div><span class="small-count">{vul($t('organ_builder.available'), { n: currentCatalog?.stops.length || 0 })}</span></div>
      {#if project.sources.length}
        {#if project.sources.length <= 4}
          <div class="source-tabs" role="group" aria-label={$t('organ_builder.choose_source')}>{#each project.sources as source, index}<button type="button" class:active={currentSource?.id === source.id} disabled={locked} on:click={() => { activeSource = source.id; query = ''; }}><span>{organProjectSourceLabel(index)}</span>{sourceName(source.id, catalogs)}</button>{/each}</div>
        {:else}
          <label class="source-picker">{$t('organ_builder.source_fallback')}<select aria-label={$t('organ_builder.choose_source_stops')} value={currentSource?.id || ''} disabled={locked} on:change={e => { activeSource = e.target.value; query = ''; }}>{#each project.sources as source, index}<option value={source.id}>{organProjectSourceLabel(index)} · {sourceName(source.id, catalogs)} · {vul($t('organ_builder.chosen'), { n: countSourceStops(source.id, project) })}</option>{/each}</select></label>
        {/if}
        <div class="register-tools"><label class="search"><span class="sr-only">{$t('organ_builder.search')}</span><input type="search" placeholder={$t('organ_builder.search_placeholder')} bind:value={query}></label><label class="check-label"><input type="checkbox" bind:checked={showSelected}> {$t('organ_builder.only_chosen')}</label><button type="button" class="btn btn-ghost btn-sm" disabled={locked || !visibleStops.length} on:click={selectVisible}>{$t('organ_builder.choose_visible')}</button><button type="button" class="btn btn-ghost btn-sm" disabled={locked || !visibleStops.length} on:click={clearVisible}>{$t('organ_builder.clear_visible')}</button><span class="field-hint">{$t('organ_builder.shift_hint')}</span></div>
        <div class="register-scroll"><table><thead><tr><th class="check-column"><span class="sr-only">{$t('organ_builder.choose')}</span></th><th>{$t('organ_builder.source_stop')}</th><th>{$t('organ_builder.target_manual')}</th></tr></thead><tbody>
          {#each visibleStops as stop (stop.id)}
            {@const selected = selectedStop(currentSource.id, stop.id, project)}
            <tr class:selected={!!selected}><td><input type="checkbox" aria-label={vul($t('organ_builder.choose_stop'), { naam: stop.name })} checked={!!selected} disabled={locked} on:click={e => { shiftDown = e.shiftKey; }} on:change={e => toggleRow(stop, e.target.checked)}></td><td><strong>{stop.name}</strong><small>{stop.manual_name} · MIDI {stop.first_midi_note}–{Math.min(127, stop.first_midi_note + stop.key_count - 1)}</small></td><td><select aria-label={vul($t('organ_builder.target_manual_for'), { naam: stop.name })} value={selected?.division_id || ''} disabled={locked || !selected} on:change={e => editStop(selected.id, { division_id: Number(e.target.value) })}><option value="" disabled>{$t('organ_builder.choose_first')}</option>{#each project.divisions as division}<option value={division.id}>{division.name}</option>{/each}</select></td></tr>
          {:else}<tr><td colspan="3" class="empty-table">{currentCatalog ? $t('organ_builder.no_results') : $t('organ_builder.not_analysed')}</td></tr>{/each}
        </tbody></table></div>
      {:else}<div class="workspace-empty"><span aria-hidden="true">♫</span><h3>{$t('organ_builder.begin_title')}</h3><p>{$t('organ_builder.begin_text')}</p></div>{/if}
    </section>

    <aside class="instrument-panel">
      <div class="panel-heading"><div><span class="eyebrow">{$t('organ_builder.step2')}</span><h2>{$t('organ_builder.manuals_title')}</h2></div></div>
      {#if project.stops.length}<p class="field-hint order-hint">{$t('organ_builder.order_hint')}</p>{/if}
      <div class="division-list">
        {#each project.divisions as division (division.id)}
          {@const assigned = project.stops.filter(stop => stop.division_id === division.id)}
          <article class="division-card">
            <div class="division-title"><label><span class="sr-only">{$t('organ_builder.manual_name')}</span><input aria-label={$t('organ_builder.manual_name')} value={division.name} maxlength="60" disabled={locked} on:input={e => editDivision(division.id, { name: e.target.value })}></label><button type="button" class="remove-division" aria-label={vul($t('organ_builder.remove_named'), { naam: division.name })} title={assigned.length ? $t('organ_builder.move_stops_first') : $t('organ_builder.remove_manual')} disabled={locked || !!assigned.length || project.divisions.length <= 1} on:click={() => removeDivision(division.id)}>×</button></div>
            <div class="division-fields"><label>MIDI<input type="number" min="1" max="16" value={division.midi_channel} disabled={locked} on:input={e => editDivision(division.id, { midi_channel: Number(e.target.value) })}></label><label>{$t('organ_builder.first_key')}<input type="number" min="0" max="127" value={division.first_midi_note} disabled={locked} on:input={e => editDivision(division.id, { first_midi_note: Number(e.target.value) })}></label><label>{$t('organ_builder.keys')}<input type="number" min="1" max="128" value={division.key_count} disabled={locked} on:input={e => editDivision(division.id, { key_count: Number(e.target.value) })}></label></div>
            <label class="check-label pedal-choice"><input type="checkbox" checked={!!division.pedal} disabled={locked} on:change={e => { project = { ...project, divisions: project.divisions.map(item => ({ ...item, pedal: item.id === division.id ? e.target.checked : e.target.checked ? false : item.pedal })) }; changed(); }}> {$t('organ_builder.pedal_manual')}</label>
            {#if assigned.length}<ul class="disposition">{#each assigned as selected, index (selected.id)}{@const naam = selected.name || catalogStop(selected, catalogs)?.name || $t('organ_builder.stop')}<li data-project-stop={selected.id} class:dragging={stopDrag?.id === selected.id} class:drop-before={stopDrag?.overId === selected.id && assigned.findIndex(stop => stop.id === stopDrag.id) > index} class:drop-after={stopDrag?.overId === selected.id && assigned.findIndex(stop => stop.id === stopDrag.id) < index}><span class="drag-stop" class:locked aria-hidden="true" title={vul($t('organ_builder.drag_stop'), { naam })} on:pointerdown={e => stopDragStart(e, selected)}>&#x2630;</span><span class="source-dot">{organProjectSourceLabel(project.sources.findIndex(source => source.id === selected.source_id))}</span><label><span class="sr-only">{vul($t('organ_builder.name_of'), { naam: catalogStop(selected, catalogs)?.name || $t('organ_builder.stop') })}</span><input aria-label={vul($t('organ_builder.project_name_for'), { naam: catalogStop(selected, catalogs)?.name || $t('organ_builder.stop') })} placeholder={catalogStop(selected, catalogs)?.name || vul($t('organ_builder.stop_n'), { n: selected.source_stop_id })} value={selected.name || ''} maxlength="120" disabled={locked} on:input={e => editStop(selected.id, { name: e.target.value.trim() ? e.target.value : null })}></label><button type="button" class="step-stop" aria-label={vul($t('organ_builder.move_stop_up'), { naam })} disabled={locked || index === 0} on:click={e => stepStop(e, selected.id, assigned[index - 1]?.id)}>▲</button><button type="button" class="step-stop" aria-label={vul($t('organ_builder.move_stop_down'), { naam })} disabled={locked || index === assigned.length - 1} on:click={e => stepStop(e, selected.id, assigned[index + 1]?.id)}>▼</button><button type="button" aria-label={vul($t('organ_builder.remove_from_selection'), { naam: catalogStop(selected, catalogs)?.name || $t('organ_builder.stop') })} disabled={locked} on:click={() => { project = chooseProjectStop(project, selected.source_id, selected.source_stop_id, false); error = ''; message = ''; }}>×</button></li>{/each}</ul>{:else}<p class="empty-division">{$t('organ_builder.no_stops')}</p>{/if}
          </article>
        {/each}
      </div>
      <button type="button" class="btn btn-secondary btn-sm add-division" disabled={locked || project.divisions.length >= 8} on:click={addDivision}>{$t('organ_builder.add_manual')}</button>
      <p class="field-hint">{$t('organ_builder.range_hint')}</p>
    </aside>
  </div>
  <footer class="project-footer"><span>{validationError ? $t(validationError) : (loaded && !dirty ? $t('organ_builder.footer_loaded') : $t('organ_builder.footer_ready'))}</span>{#if projectPath}<small title={projectPath}>{projectPath}</small>{/if}</footer>
</section>

<style>
  .organ-builder{padding:24px 24px 32px;background:var(--bg-dark);color:var(--text);box-sizing:border-box;min-height:100%;overflow:auto}
  .project-heading{display:flex;justify-content:space-between;gap:20px;align-items:center;margin-bottom:20px}
  .eyebrow{color:var(--text-muted);font-size:10px;font-weight:600;letter-spacing:.15em}
  h1{font:500 29px/1.2 Georgia,serif;margin:4px 0 7px}h2{font:500 18px/1.25 Georgia,serif;margin:4px 0 0}h3{font:500 17px/1.3 Georgia,serif;margin:8px 0}
  .project-heading p{font-size:13px;color:var(--text-secondary);margin:0;line-height:1.5}
  .project-tally{border:1px solid var(--stop-porcelain-border);background:var(--bg-panel);border-radius:8px;display:flex;align-items:center;gap:12px;padding:10px 16px;min-width:125px}
  .project-tally strong{font:400 32px/1 Georgia,serif;color:var(--primary)}.project-tally span{font-size:11px;color:var(--text-secondary);max-width:85px;line-height:1.5}
  .project-toolbar{position:sticky;top:0;z-index:7;background:var(--bg-dark);border-bottom:1px solid var(--stop-porcelain-border);display:flex;gap:8px;align-items:center;flex-wrap:wrap;padding:10px 0 14px}
  .toolbar-actions{display:flex;gap:8px;flex-wrap:wrap;margin-left:auto}.draft-state{color:var(--text-muted);font-size:11px;margin-left:6px}.draft-state.dirty:before{content:'●';color:var(--primary);padding-right:6px}
  .project-settings{display:flex;align-items:start;gap:20px;margin:20px 0;flex-wrap:wrap}.project-name{flex:1;min-width:220px}.project-settings>label:not(.project-name){width:230px}.console-link{align-self:center}
  label{display:flex;flex-direction:column;gap:5px;color:var(--text-secondary);font-size:11px;font-weight:500;min-width:0}
  input:not([type=checkbox]),select{box-sizing:border-box;width:100%;min-width:0;border:1px solid var(--stop-porcelain-border);background:var(--bg-elevated);color:var(--text);border-radius:5px;padding:8px;font:inherit;font-size:12px;font-weight:400;line-height:1.3;min-height:34px}
  input:focus,select:focus{outline:2px solid var(--primary);outline-offset:1px}input[type=checkbox]{accent-color:var(--primary);width:16px;height:16px;margin:0;flex-shrink:0}.project-name input{font:500 19px/1.3 Georgia,serif}
  .sources-heading{display:flex;align-items:center;justify-content:space-between;gap:14px;flex-wrap:wrap;margin:20px 0 12px}.sources-heading h2{margin-top:0}.sources-heading button{flex-shrink:0}.source-picker{margin-bottom:12px}.field-hint{font-size:10px;color:var(--text-muted);line-height:1.6;font-weight:400}.sources{display:grid;grid-template-columns:1fr 1fr;gap:18px}
  .source-card{position:relative;min-width:0;background:var(--bg-panel);border:1px solid var(--stop-porcelain-border);border-radius:10px;padding:17px 18px;border-top:3px solid var(--primary);box-shadow:var(--shadow-sm)}
  .source-card.empty{border-top-color:var(--stop-porcelain-border);background:var(--bg-dark)}.source-top{display:flex;align-items:center;gap:11px}.source-top>div{min-width:0;flex:1}.source-top h2{overflow-wrap:anywhere;font-size:18px}
  .source-letter{width:34px;height:34px;border-radius:50%;display:flex;align-items:center;justify-content:center;background:var(--accent-soft);color:var(--primary);font:500 19px/1 Georgia,serif;flex-shrink:0}
  .source-count{font-size:10px;color:var(--text-muted);white-space:nowrap}.source-path{font-size:10px;color:var(--text-muted);overflow-wrap:anywhere;line-height:1.5;margin:12px 0}.empty-description{font-size:12px;color:var(--text-secondary);line-height:1.7;max-width:400px;min-height:34px;margin:15px 0}
  .source-buttons{display:flex;gap:6px;align-items:center;flex-wrap:wrap;margin-bottom:14px}.source-buttons .remove{margin-left:auto;font-size:20px;color:var(--text-muted);padding:0 7px;min-width:26px}
  .source-tuning{display:grid;grid-template-columns:minmax(120px,2fr) minmax(75px,1fr) minmax(65px,.8fr) minmax(65px,.8fr);gap:10px;border-top:1px solid var(--stop-porcelain-border);padding-top:14px}.source-room{display:grid;grid-template-columns:1fr 1fr;gap:10px;margin-top:12px}.room-card{display:flex;align-items:center;gap:14px;flex-wrap:wrap;padding:14px 17px;margin:0 0 18px;background:var(--bg-panel);border:1px solid var(--stop-porcelain-border);border-radius:8px}.room-title{flex:1;min-width:220px}.room-title h2{margin:0 0 3px}.room-name{font-size:12px;overflow-wrap:anywhere;max-width:220px}.room-mix{width:180px}.room-mix input[type=range]{padding:0;border:0;min-height:4px;height:4px;margin:12px 0;border-radius:2px;background:var(--stop-porcelain-border)}.tuning-hint{margin:8px 0 0}.perspective{max-width:300px;margin-top:12px}
  .source-error{font-size:11px;color:var(--error);border-left:3px solid var(--error);padding-left:8px;line-height:1.5;margin-top:12px}.source-warnings{font-size:11px;line-height:1.6;color:var(--text-secondary);margin-top:12px}.source-warnings summary{cursor:pointer}.source-warnings ul{padding-left:17px}
  .acoustics-note{display:flex;gap:12px;align-items:center;padding:13px 17px;margin:18px 0;background:var(--accent-soft-hover);border:1px solid var(--stop-porcelain-border);border-radius:8px;color:var(--text-secondary)}.acoustics-note>span{font:400 28px/1 Georgia,serif;color:var(--primary)}.acoustics-note p{margin:0;font-size:11px;line-height:1.7}.acoustics-note strong{font-weight:600}
  .project-workspace{display:grid;grid-template-columns:minmax(0,1.3fr) minmax(330px,1fr);gap:18px;align-items:start}.register-panel,.instrument-panel{min-width:0;border:1px solid var(--stop-porcelain-border);background:var(--bg-panel);border-radius:10px;padding:16px}
  .panel-heading{display:flex;gap:12px;align-items:center;justify-content:space-between;margin-bottom:15px}.small-count{font-size:10px;color:var(--text-muted);white-space:nowrap}.source-tabs{display:flex;flex-wrap:wrap;gap:5px;padding:3px;background:var(--bg-dark);border:1px solid var(--stop-porcelain-border);border-radius:7px;margin-bottom:12px}
  .source-tabs button{display:flex;gap:7px;align-items:center;flex:1 1 40%;min-width:0;background:transparent;border:0;border-radius:4px;padding:8px;color:var(--text-secondary);font:inherit;font-size:11px;font-weight:500;line-height:1.4;text-align:left;cursor:pointer;overflow-wrap:anywhere}.source-tabs button.active{background:var(--bg-elevated);box-shadow:var(--shadow-sm);color:var(--text)}.source-tabs button span{font-family:Georgia,serif;color:var(--primary);border:1px solid var(--stop-porcelain-border);border-radius:4px;padding:0 5px}
  .register-tools{display:flex;gap:9px;align-items:center;flex-wrap:wrap;margin-bottom:10px}.search{flex:1;min-width:170px}.check-label{display:flex;flex-direction:row;align-items:center;gap:7px;font-size:10px;font-weight:400}.register-scroll{overflow:auto;max-height:550px;margin:0 -5px}
  table{border-collapse:collapse;width:100%;font-size:11px;text-align:left}th{position:sticky;top:0;z-index:1;background:var(--bg-panel);color:var(--text-muted);font-size:10px;font-weight:500;padding:10px 7px;border-bottom:1px solid var(--stop-porcelain-border)}td{border-bottom:1px solid var(--stop-porcelain-border);padding:10px 7px;vertical-align:middle}.check-column{width:22px}td:nth-child(2){min-width:110px}td:nth-child(3){min-width:100px;width:35%}td strong{font-size:12px;font-weight:500;display:block;overflow-wrap:anywhere}td small{font-size:10px;display:block;margin-top:5px;color:var(--text-muted)}tr.selected td{background:var(--accent-soft-hover)}td select{font-size:11px;padding:6px}.empty-table{text-align:center;color:var(--text-muted);padding:25px 12px}
  .workspace-empty{text-align:center;color:var(--text-secondary);padding:50px 24px}.workspace-empty>span{font:400 38px/1 Georgia,serif;color:var(--primary)}.workspace-empty p{font-size:12px;line-height:1.7;max-width:330px;margin:0 auto}
  .division-list{display:flex;flex-direction:column;gap:12px}.division-card{padding:12px;border:1px solid var(--stop-porcelain-border);background:var(--bg-dark);border-radius:7px}.division-title{display:flex;gap:8px;align-items:center;margin-bottom:10px}.division-title label{flex:1}.division-title input{font:500 15px/1.3 Georgia,serif;background:transparent;border-color:transparent;padding:3px 0;min-height:28px}.division-title input:focus{background:var(--bg-elevated);padding:3px 5px}.remove-division{border:0;background:transparent;color:var(--text-muted);font:inherit;font-size:20px;font-weight:400;line-height:1;cursor:pointer;padding:4px}.remove-division:disabled{opacity:.35;cursor:default}.division-fields{display:grid;grid-template-columns:1fr 1fr 1fr;gap:9px}.division-fields label{font-size:10px}.division-fields input{font-size:11px;min-height:30px;padding:6px}.pedal-choice{margin-top:10px}.disposition{list-style:none;padding:0;margin:12px 0 0}.disposition li{display:flex;align-items:center;gap:6px;border-top:1px solid var(--stop-porcelain-border);padding:6px 0}.source-dot{color:var(--primary);font:500 11px/1 Georgia,serif;border:1px solid var(--stop-porcelain-border);border-radius:3px;padding:3px 4px}.disposition label{flex:1}.disposition input{font-size:11px;background:transparent;border-color:transparent;padding:4px 3px;min-height:26px}.disposition input:focus{background:var(--bg-elevated);border-color:var(--stop-porcelain-border)}.disposition input::placeholder{color:var(--text-secondary);opacity:1}.disposition button{border:0;background:transparent;color:var(--text-muted);cursor:pointer;font-size:17px}.disposition .step-stop{font-size:10px;padding:4px 3px}.disposition .step-stop:disabled{opacity:.3;cursor:default}.drag-stop{cursor:grab;touch-action:none;user-select:none;color:var(--text-muted);font-size:13px;padding:4px 2px}.drag-stop.locked{opacity:.3;cursor:default}.disposition li.dragging{opacity:.5}.disposition li.drop-before{box-shadow:inset 0 2px var(--primary)}.disposition li.drop-after{box-shadow:inset 0 -2px var(--primary)}.order-hint{margin:8px 0 10px}.empty-division{font-size:10px;color:var(--text-muted);margin:12px 0 0;font-style:italic}.add-division{width:100%;margin:12px 0 0}.instrument-panel>.field-hint{margin:12px 0 0}
  .notice{display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap;padding:12px 14px;margin:12px 0;font-size:12px;line-height:1.6;border:1px solid var(--stop-porcelain-border);border-left:4px solid var(--warning);border-radius:6px;background:var(--bg-panel)}.notice>div{display:flex;gap:8px}.notice.error{border-left-color:var(--error)}.notice.success{border-left-color:var(--success)}.project-footer{display:flex;justify-content:space-between;gap:12px;flex-wrap:wrap;padding:16px 0;font-size:11px;color:var(--text-secondary)}.project-footer small{color:var(--text-muted);font-size:10px;overflow-wrap:anywhere}.sr-only{position:absolute;width:1px;height:1px;padding:0;margin:-1px;overflow:hidden;clip:rect(0,0,0,0);white-space:nowrap;border:0}
  @media(max-width:1100px){.organ-builder{padding:16px}.toolbar-actions{margin-left:0}.project-workspace{grid-template-columns:minmax(0,1.15fr) minmax(300px,1fr)}.source-tuning{grid-template-columns:1fr 1fr 1fr}.source-tuning>label:first-child{grid-column:1/-1}.source-count{display:none}}
  @media(max-width:850px){.sources,.project-workspace{grid-template-columns:1fr}.project-tally{display:none}.source-tuning{grid-template-columns:2fr 1fr 1fr 1fr}.source-tuning>label:first-child{grid-column:auto}.project-toolbar{position:static}.project-settings>label:not(.project-name){width:210px}.register-scroll{max-height:420px}}
  @media(pointer:coarse){input:not([type=checkbox]),select{min-height:44px;font-size:16px}.source-tabs button{min-height:44px}.disposition button,.remove-division{min-width:40px;min-height:40px}.drag-stop{padding:12px 10px}.disposition input,.division-fields input{min-height:40px;font-size:14px}}
</style>
