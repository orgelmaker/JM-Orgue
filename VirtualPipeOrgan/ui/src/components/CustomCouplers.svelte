<script>
  // Eigen koppels (Pro): zelf kiezen op welk klavier je speelt, welk werk meeklinkt, op welke
  // toonafstand en met welke speelwijze. De wipper zelf staat daarna tussen de gewone koppels.
  import { createEventDispatcher, onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { confirm } from '@tauri-apps/plugin-dialog';
  import { t, tx } from '../lib/i18n.js';
  import { intervalLabel, couplerSummary, PULSE_MIN, PULSE_MAX, PULSE_DEFAULT } from '../lib/customCoupler.js';

  export let organInfo = null;

  const dispatch = createEventDispatcher();
  let couplers = [];
  let form = null;        // het koppel dat wordt bewerkt, of null
  let learning = 0;       // 0 = niet, 1 = wacht op de eerste toets, 2 = op de tweede
  let busy = false;
  let error = '';
  let loadedFor = null;

  $: divisions = (organInfo?.divisions || []).filter(d => !d.__toy_division);
  $: divisionName = name => { const d = divisions.find(x => x.name === name); return d ? (d.display_name || d.name) : name; };
  $: if (organInfo?.id !== loadedFor) { loadedFor = organInfo?.id ?? null; form = null; error = ''; refresh(); }

  async function refresh() {
    try { couplers = await invoke('get_eigen_koppels'); } catch (e) { couplers = []; }
  }

  function startNew() {
    stopLearning();
    error = '';
    form = {
      nummer: 0, name: '', source_division: divisions[0]?.name || '',
      destination_division: (divisions[1] || divisions[0])?.name || '',
      keyshift: 0, pizzicato: false, pulse_ms: PULSE_DEFAULT,
    };
  }

  function edit(coupler) {
    stopLearning();
    error = '';
    form = { ...coupler };
  }

  function cancel() {
    stopLearning();
    form = null;
    error = '';
  }

  async function save() {
    if (!form || busy) return;
    stopLearning();
    const keyshift = Math.round(Number(form.keyshift));
    if (!form.name.trim()) { error = tx('couplers.custom_need_name'); return; }
    if (!Number.isFinite(keyshift) || keyshift < -127 || keyshift > 127) { error = tx('couplers.custom_bad_interval'); return; }
    if (!form.pizzicato && keyshift === 0 && form.source_division === form.destination_division) {
      error = tx('couplers.custom_no_effect');
      return;
    }
    busy = true;
    error = '';
    try {
      const isNew = !form.nummer;
      const saved = await invoke('save_eigen_koppel', { koppel: {
        ...form, name: form.name.trim(), keyshift,
        pulse_ms: Math.min(PULSE_MAX, Math.max(PULSE_MIN, Math.round(Number(form.pulse_ms)) || PULSE_DEFAULT)),
      } });
      form = null;
      await refresh();
      dispatch('changed', { id: `eigen-${saved.nummer}`, added: isNew });
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function remove(coupler) {
    if (busy) return;
    const ok = await confirm(tx('couplers.custom_delete_confirm').replace('{name}', coupler.name),
      { title: tx('couplers.custom_title'), okLabel: tx('couplers.custom_delete'), cancelLabel: tx('couplers.custom_cancel') });
    if (!ok) return;
    busy = true;
    error = '';
    try {
      await invoke('delete_eigen_koppel', { nummer: coupler.nummer });
      if (form?.nummer === coupler.nummer) form = null;
      await refresh();
      dispatch('changed', { id: `eigen-${coupler.nummer}`, added: false });
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  // Speel twee toetsen: de tweede min de eerste is de toonafstand, met richting.
  let learnRun = 0;
  async function learnInterval() {
    if (learning || !form) return;
    const run = ++learnRun;
    error = '';
    learning = 1;
    try {
      const first = await invoke('learn_keyboard_note');
      if (run !== learnRun) return;
      if (!first) { error = tx('learn.key_timeout_first'); return; }
      learning = 2;
      const second = await invoke('learn_keyboard_note');
      if (run !== learnRun) return;
      if (!second) { error = tx('learn.key_timeout_second'); return; }
      if (form) form.keyshift = second[1] - first[1];
    } catch (e) {
      if (run === learnRun) error = String(e);
    } finally {
      if (run === learnRun) learning = 0;
    }
  }

  function stopLearning() {
    if (!learning) return;
    learnRun++;
    learning = 0;
    invoke('cancel_keyboard_note_learn').catch(() => {});
  }

  onDestroy(stopLearning);
</script>

<div class="midi-mapping-header" style="margin-top: 1.2rem;">
  <h3>{$t('couplers.custom_title')}</h3>
</div>
<p class="settings-hint" style="margin: 0 0 0.5rem;">{$t('couplers.custom_hint')}</p>

{#each couplers as coupler (coupler.nummer)}
  <div class="custom-row" data-testid="custom-coupler-row">
    <strong>{coupler.name}</strong>
    <span>{couplerSummary(coupler, divisionName, $t)}</span>
    <button class="btn btn-secondary btn-sm" disabled={busy} on:click={() => edit(coupler)}>{$t('couplers.custom_edit')}</button>
    <button class="btn btn-ghost btn-sm" disabled={busy} on:click={() => remove(coupler)}>{$t('couplers.custom_delete')}</button>
  </div>
{/each}

{#if !form}
  <button class="btn btn-secondary btn-sm" data-testid="custom-coupler-add" disabled={busy || !divisions.length}
    on:click={startNew}>+ {$t('couplers.custom_add')}</button>
{:else}
  <div class="custom-form" data-testid="custom-coupler-form">
    <label>
      <span>{$t('couplers.custom_name')}</span>
      <input type="text" maxlength="60" bind:value={form.name} placeholder={$t('couplers.custom_name_placeholder')} data-testid="custom-coupler-name" />
    </label>
    <label>
      <span>{$t('couplers.custom_source')}</span>
      <select bind:value={form.source_division} data-testid="custom-coupler-source">
        {#each divisions as d (d.name)}<option value={d.name}>{d.display_name || d.name}</option>{/each}
      </select>
    </label>
    <label>
      <span>{$t('couplers.custom_destination')}</span>
      <select bind:value={form.destination_division} data-testid="custom-coupler-destination">
        {#each divisions as d (d.name)}<option value={d.name}>{d.display_name || d.name}</option>{/each}
      </select>
    </label>
    <div class="field">
      <span>{$t('couplers.custom_interval')}</span>
      <div class="interval">
        <input type="number" min="-127" max="127" step="1" bind:value={form.keyshift} disabled={learning > 0} data-testid="custom-coupler-interval" />
        <em>{$t('couplers.custom_semitones')}</em>
        {#if learning}
          <span class="learning" role="status">{learning === 1 ? $t('couplers.custom_learn_first') : $t('couplers.custom_learn_second')}</span>
          <button class="btn btn-ghost btn-sm" on:click={stopLearning}>{$t('couplers.custom_cancel')}</button>
        {:else}
          <button class="btn btn-secondary btn-sm" data-testid="custom-coupler-learn" on:click={learnInterval}>{$t('couplers.custom_learn')}</button>
        {/if}
      </div>
      <small data-testid="custom-coupler-interval-name">{intervalLabel(Number(form.keyshift), $t)}</small>
    </div>
    <div class="field">
      <span>{$t('couplers.custom_mode')}</span>
      <div class="modes">
        <label><input type="radio" bind:group={form.pizzicato} value={false} /> {$t('couplers.custom_sustain')}</label>
        <label><input type="radio" bind:group={form.pizzicato} value={true} data-testid="custom-coupler-pizzicato" /> {$t('couplers.custom_pizzicato')}</label>
      </div>
      <small>{form.pizzicato ? $t('couplers.custom_pizzicato_hint') : $t('couplers.custom_sustain_hint')}</small>
    </div>
    {#if form.pizzicato}
      <label>
        <span>{$t('couplers.custom_pulse')}</span>
        <div class="interval">
          <input type="range" min={PULSE_MIN} max={PULSE_MAX} step="10" bind:value={form.pulse_ms} data-testid="custom-coupler-pulse" />
          <em>{form.pulse_ms} ms</em>
        </div>
      </label>
    {/if}
    {#if error}<p class="fout" role="alert">{error}</p>{/if}
    <div class="actions">
      <button class="btn btn-ghost btn-sm" disabled={busy} on:click={cancel}>{$t('couplers.custom_cancel')}</button>
      <button class="btn btn-primary btn-sm" data-testid="custom-coupler-save" disabled={busy} on:click={save}>{$t('couplers.custom_save')}</button>
    </div>
  </div>
{/if}
{#if error && !form}<p class="fout" role="alert">{error}</p>{/if}

<style>
  .custom-row { display: flex; flex-wrap: wrap; align-items: center; gap: 0.3rem 0.7rem; padding: 0.3rem 0; }
  .custom-row strong { min-width: 8rem; }
  .custom-row span { flex: 1; min-width: 12rem; color: var(--text-muted); font-size: 0.78rem; }
  .custom-form { display: grid; gap: 0.6rem; max-width: 34rem; margin-top: 0.5rem; padding: 0.8rem; border: var(--border-subtle); border-radius: 8px; }
  .custom-form label, .field { display: grid; gap: 0.2rem; }
  .custom-form label > span, .field > span { font-size: 0.75rem; font-weight: 600; }
  .custom-form input[type="text"], .custom-form select { width: 100%; box-sizing: border-box; font: inherit; }
  .interval, .modes { display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem 0.7rem; }
  .interval input[type="number"] { width: 5rem; font: inherit; }
  .interval input[type="range"] { flex: 1; min-width: 10rem; }
  .interval em { font-style: normal; color: var(--text-muted); font-size: 0.78rem; }
  .modes label { display: inline-flex; align-items: center; gap: 0.3rem; font-weight: 400; }
  .learning { color: var(--primary); font-size: 0.78rem; }
  small { color: var(--text-muted); font-size: 0.72rem; line-height: 1.35; }
  .actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
  .fout { color: var(--error); font-size: 0.75rem; margin: 0; }
</style>
