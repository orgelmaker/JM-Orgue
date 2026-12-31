<script>
  import { createEventDispatcher, onDestroy, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { t } from '../lib/i18n.js';

  export let organInfo = null;
  export let audioDevices = [];
  export let selectedAudioDevice = null;
  export let audioRunning = false;
  export let testChannel = 0;
  export let audioChannels = 0;
  export let activeProfile = null;
  export let headphoneDevice = '';
  export let divisionOutputChannels = {};
  export let routesReady = false;
  export let routeReadError = '';
  export let routingNeedsReload = false;
  export let outputSwitching = false;
  export let saveDivisionOutputs;
  export let applyAudioOutput;
  export let midiDevices = [];
  export let selectedMidiDevice = null;
  export let midiConnected = false;
  export let midiMapByDiv = {};
  export let swellBindings = {};
  export let learningSwellDivision = null;
  export let learnSwell;
  export let closeSwell = () => {};
  export let finish;

  const dispatch = createEventDispatcher();
  let step = 1;
  let chosenOutput = null;
  let busy = false;
  let toneActive = false;
  let toneTimer;
  let learning = null;
  let ownedSwell = null;
  let error = '';
  let mounted = true;
  $: output = chosenOutput ?? selectedAudioDevice;
  $: inputs = midiDevices.filter(device => device.is_input);
  $: divisions = (organInfo?.divisions || []).filter(division => !division.__toy_division);
  $: outputPairs = Array.from({ length: Math.ceil(audioChannels / 2) }, (_, i) =>
    i * 2 + 1 < audioChannels ? [i * 2, i * 2 + 1] : [i * 2]);
  $: enclosures = [
    ...divisions.filter(division => division.has_swell).map(d => ({ id: d.name, name: d.display_name || d.name })),
    ...(organInfo?.acoustics?.valid ? organInfo.acoustics.enclosures || [] : []).map(e => ({ id: e.swell_name, name: e.name })),
  ];

  async function stopTone() {
    clearTimeout(toneTimer);
    if (!toneActive) return;
    toneActive = false;
    try { await invoke('set_output_test_signal', { channel: null }); }
    catch (e) { if (mounted) error = String(e); }
  }

  onDestroy(() => {
    mounted = false;
    if (learning) invoke('cancel_keyboard_note_learn').catch(() => {});
    stopTone();
    if (ownedSwell !== null) closeSwell(ownedSwell);
  });

  async function useOutput(action) {
    if (busy) return;
    busy = true;
    error = '';
    try {
      await stopTone();
      if (chosenOutput !== null || (action === 'test' && !audioRunning)) {
        dispatch('selectAudioDevice', output);
        await tick();
        if (await applyAudioOutput() !== 'ok') {
          error = $t('audio.switch_failed');
          return;
        }
        chosenOutput = null;
      }
      if (!mounted) return;
      if (action === 'test') {
        toneActive = true;
        await invoke('set_output_test_signal', { channel: testChannel, kind: 1, levelDb: -24 });
        if (mounted) toneTimer = setTimeout(stopTone, 700);
      } else if (action === 'next') {
        step = 2;
      }
    } catch (e) {
      error = String(e);
      await stopTone();
    } finally {
      busy = false;
    }
  }

  async function updateRoute(division, group, enabled) {
    if (busy || outputSwitching || !routesReady || chosenOutput !== null) return;
    const current = Array.isArray(divisionOutputChannels[division]) ? divisionOutputChannels[division] : [];
    let channels = [];
    if (group) {
      channels = enabled ? [...new Set([...current, ...group])].sort((a, b) => a - b)
                         : current.filter(ch => !group.includes(ch));
    }
    busy = true;
    error = '';
    try { await saveDivisionOutputs(division, channels); }
    catch (e) { if (mounted) error = String(e); }
    finally { busy = false; }
  }

  // Keep the displayed selection at its confirmed value until the backend
  // acknowledges the new route, including when a write fails.
  function changeRoute(event, division, group, channels) {
    const input = event.currentTarget;
    const enabled = input.checked;
    input.checked = group.every(ch => channels.includes(ch));
    input.indeterminate = !input.checked && group.some(ch => channels.includes(ch));
    updateRoute(division, group, enabled);
  }

  async function learnKeyboard(division) {
    if (learning || !midiConnected) return;
    const organId = organInfo?.id;
    learning = division;
    error = '';
    try {
      const note = await invoke('learn_keyboard_note');
      if (!mounted || organId !== organInfo?.id) return;
      if (!note) {
        error = $t('learn.key_timeout_first');
        return;
      }
      dispatch('setMidiMapping', { division, channel: note[0], transpose: midiMapByDiv[division]?.transpose ?? 0 });
    } catch (e) {
      if (mounted) error = String(e);
    } finally {
      learning = null;
    }
  }

  async function complete() {
    busy = true;
    error = '';
    try { await finish(organInfo?.id); }
    catch (e) { error = String(e); }
    finally { busy = false; }
  }
</script>

<section class="basic" data-testid="basic-settings" aria-labelledby="basic-title">
  <div class="card">
    <h2 id="basic-title">{$t('basic_setup.title')}</h2>
    <ol class="steps">
      <li aria-current={step === 1 ? 'step' : undefined}><span>1</span>{$t('settings.audio_output')}</li>
      <li aria-current={step === 2 ? 'step' : undefined}><span>2</span>{$t('basic_setup.keyboards')}</li>
    </ol>
    {#if step === 1}
      <label for="basic-output">{$t('settings.audio_output')}</label>
      {#if audioDevices.length}
        <select id="basic-output" disabled={busy} value={output} on:change={e => { chosenOutput = e.currentTarget.value; }}>
          {#each audioDevices as device}<option value={device.name}>{device.name}</option>{/each}
        </select>
      {:else}
        <p>{$t('settings.no_audio_devices')}</p>
      {/if}
      {#if chosenOutput !== null}
        <button class="btn" disabled={busy || outputSwitching} on:click={() => useOutput('apply')}>{$t('settings.audio_apply')}</button>
      {/if}
      <button class="btn" data-testid="basic-test-tone" disabled={busy || outputSwitching || toneActive || !audioDevices.length}
        on:click={() => useOutput('test')}>{$t('basic_setup.test_tone')}</button>
      <label class="headphones" for="basic-headphones">{$t('basic_setup.headphones')}</label>
      <select id="basic-headphones" data-testid="basic-headphones" value={headphoneDevice}
        disabled={busy || outputSwitching || activeProfile === 'headphones'}
        on:change={e => dispatch('setHeadphones', e.currentTarget.value)}>
        <option value="">{$t('basic_setup.headphones_none')}</option>
        {#if headphoneDevice && !audioDevices.some(device => device.name === headphoneDevice)}<option value={headphoneDevice}>{headphoneDevice}</option>{/if}
        {#each audioDevices as device}<option value={device.name}>{device.name}</option>{/each}
      </select>
      <p class="hint">{$t('basic_setup.headphones_hint')}</p>
      {#if organInfo?.id && divisions.length}
        <section class="routing" aria-labelledby="basic-routing-title" data-testid="basic-output-routing">
          <h3 id="basic-routing-title">{$t('basic_setup.division_outputs')}</h3>
          {#if !audioRunning || audioChannels < 1}
            <p>{$t('basic_setup.activate_output')}</p>
          {:else}
            {#if activeProfile === 'speakers' || activeProfile === 'headphones'}
              <p>{activeProfile === 'speakers' ? $t('settings.audio_profile_speakers') : $t('settings.audio_profile_headphones')}</p>
            {/if}
            {#if routeReadError}
              <p role="alert">{routeReadError}</p>
              {#if routingNeedsReload}
                <button class="btn" on:click={() => dispatch('reloadOrgan')}>{$t('perspectives.reload_now')}</button>
              {:else}
                <button class="btn" on:click={() => dispatch('refreshRoutes')}>{$t('learn.retry')}</button>
              {/if}
            {/if}
            {#each divisions as division (division.name)}
              {@const channels = Array.isArray(divisionOutputChannels[division.name]) ? divisionOutputChannels[division.name] : []}
              {@const outside = channels.filter(ch => ch >= audioChannels)}
              <fieldset data-division={division.name} disabled={busy || outputSwitching || !routesReady || chosenOutput !== null}>
                <legend>{division.display_name || division.name}</legend>
                <div class="pairs">
                  {#each outputPairs as pair (pair[0])}
                    <label>
                      <input type="checkbox" data-output-start={pair[0]} checked={pair.every(ch => channels.includes(ch))}
                        indeterminate={pair.length > 1 && pair.filter(ch => channels.includes(ch)).length === 1}
                        on:change={e => changeRoute(e, division.name, pair, channels)} />
                      {pair.map(ch => ch + 1).join('–')}
                    </label>
                  {/each}
                  <button class="btn btn-ghost btn-sm route-default" data-testid="basic-output-default"
                    aria-pressed={channels.length === 0} disabled={!channels.length}
                    on:click={() => updateRoute(division.name, null, false)}>
                    {#if !channels.length}<span aria-hidden="true">✓</span>{/if}
                    {$t('basic_setup.default_outputs').replace('{channels}', audioChannels > 1 ? '1–2' : '1')}
                  </button>
                </div>
                {#if outside.length}
                  <p>{outside.length === channels.length
                    ? $t('settings.channel_out_of_range')
                    : $t('settings.channel_partly_out_of_range').replace('{list}', outside.map(ch => ch + 1).join(', '))}</p>
                {/if}
                {#if audioChannels >= 2}
                  <details>
                    <summary>{$t('basic_setup.single_outputs')}</summary>
                    <div class="pairs">
                      {#each Array(audioChannels) as _, ch}
                        <label><input type="checkbox" data-output-channel={ch} checked={channels.includes(ch)}
                          on:change={e => changeRoute(e, division.name, [ch], channels)} />
                          {audioChannels === 2 ? (ch === 0 ? $t('settings.channel_left') : $t('settings.channel_right')) : ch + 1}
                        </label>
                      {/each}
                    </div>
                  </details>
                {/if}
              </fieldset>
            {/each}
          {/if}
        </section>
      {/if}
    {:else}
      <label for="basic-input">{$t('settings.midi_input')}</label>
      {#if inputs.length || (selectedMidiDevice && selectedMidiDevice !== 'all')}
        <select id="basic-input" value={selectedMidiDevice || 'all'} disabled={!!learning || learningSwellDivision !== null}
          on:change={e => {
            const requested = e.currentTarget.value;
            e.currentTarget.value = selectedMidiDevice || 'all';
            dispatch('connectMidi', requested);
          }}>
          <option value="all">{$t('basic_setup.all_inputs')}</option>
          {#if selectedMidiDevice && selectedMidiDevice !== 'all' && !inputs.some(d => d.name === selectedMidiDevice)}
            <option value={selectedMidiDevice} disabled>{selectedMidiDevice} · {$t('status_bar.midi_disconnected')}</option>
          {/if}
          {#each inputs as device}<option value={device.name}>{device.name}</option>{/each}
        </select>
      {:else}
        <p>{$t('settings.midi_no_input_devices')}</p>
      {/if}
      {#if organInfo?.id}
        <p>{$t('wizard.step_keyboards_hint')}</p>
        {#each divisions as division (division.name)}
          <div class="row">
            <strong>{division.display_name || division.name}</strong>
            <span>{midiMapByDiv[division.name]?.channel != null
              ? $t('settings.midi_channel') + ' ' + (midiMapByDiv[division.name].channel + 1)
              : $t('wizard.not_learned')}</span>
            <button class="btn" disabled={!midiConnected || !!learning || learningSwellDivision !== null}
              on:click={() => learnKeyboard(division.name)}>
              {learning === division.name ? $t('notation.learn_channel_waiting') : $t('wizard.learn')}
            </button>
          </div>
        {/each}
        {#if enclosures.length}
          <details>
            <summary>{$t('basic_setup.optional_swell')}</summary>
            {#each enclosures as enclosure (enclosure.id)}
              <div class="row">
                <strong>{enclosure.name}</strong>
                <span>{swellBindings[enclosure.id] ? $t('wizard.learned') : $t('wizard.not_learned')}</span>
                <button class="btn" disabled={!midiConnected || !!learning || learningSwellDivision !== null}
                  on:click={() => { ownedSwell = enclosure.id; learnSwell(enclosure.id); }}>{$t('wizard.learn')}</button>
              </div>
            {/each}
          </details>
        {/if}
      {:else}
        <p>{$t('register_panel.select_from_library')}</p>
      {/if}
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
    <footer>
      {#if step === 1}
        <button class="btn btn-primary" data-testid="basic-next" on:click={() => useOutput('next')} disabled={busy || outputSwitching}>{$t('wizard.next')}</button>
      {:else}
        <button class="btn" disabled={busy || !!learning} on:click={() => { step = 1; error = ''; }}>{$t('wizard.back')}</button>
        <button class="btn btn-primary" data-testid="basic-play" disabled={busy || !!learning || learningSwellDivision !== null}
          on:click={complete}>{organInfo?.id ? $t('basic_setup.play') : $t('library.open_button')}</button>
      {/if}
    </footer>
  </div>
</section>

<style>
  .basic { width: 100%; min-height: 0; overflow: auto; padding: clamp(1rem, 4vw, 3rem); box-sizing: border-box; }
  .card { max-width: 39rem; margin: 0 auto; padding: clamp(1rem, 3vw, 2rem); background: var(--bg-panel); color: var(--text); border: var(--border-subtle); border-radius: 12px; }
  h2 { font-size: 1.4rem; margin: 0 0 1.3rem; }
  .steps { display: flex; flex-wrap: wrap; gap: .75rem 1.25rem; padding: 0 0 1rem; margin: 0 0 1.5rem; border-bottom: var(--border-subtle); list-style: none; }
  li { display: flex; align-items: center; gap: .45rem; color: var(--text-muted); }
  li[aria-current] { color: var(--text); font-weight: 600; }
  li span { display: grid; place-items: center; width: 1.55rem; height: 1.55rem; border: 1px solid currentColor; border-radius: 50%; }
  li[aria-current] span { background: var(--text); color: var(--bg-panel); }
  label, summary { display: block; font-weight: 600; }
  select { display: block; width: 100%; max-width: 100%; margin: .5rem 0 1rem; font: inherit; }
  p, .row span { color: var(--text-secondary); }
  .headphones { margin-top: 1.5rem; }
  .hint { margin: -.5rem 0 0; font-size: .9rem; }
  .row { display: flex; flex-wrap: wrap; align-items: center; gap: .35rem .75rem; padding: .5rem 0; }
  .row strong { margin-right: auto; }
  .routing { margin-top: 1.5rem; }
  h3 { font-size: 1.1rem; margin-bottom: .4rem; }
  fieldset { margin: .75rem 0 0; border: var(--border-subtle); border-radius: 6px; padding: .6rem .8rem; }
  legend { font-weight: 600; }
  .pairs { display: flex; flex-wrap: wrap; align-items: center; gap: .45rem .8rem; }
  .pairs label { display: inline-flex; gap: .25rem; align-items: center; font-weight: 400; cursor: pointer; }
  .route-default[aria-pressed="true"] { opacity: 1; background: var(--bg-elevated); color: var(--text); font-weight: 600; }
  fieldset details { margin-top: .5rem; }
  fieldset summary { color: var(--text-secondary); font-weight: 400; }
  details .pairs { margin-top: .4rem; }
  details { margin-top: 1rem; }
  summary { display: list-item; cursor: pointer; }
  footer { margin-top: 1.65rem; display: flex; flex-wrap: wrap; justify-content: flex-end; gap: .6rem; }
</style>
