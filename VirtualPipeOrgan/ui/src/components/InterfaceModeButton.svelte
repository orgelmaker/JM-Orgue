<script>
  import { createEventDispatcher, onDestroy } from 'svelte';
  import { t } from '../lib/i18n.js';

  export let simpleMode;
  export let disabled = false;
  const dispatch = createEventDispatcher();
  const holdMs = 3000;
  let source = null;
  let timeout;
  let hintTimer;
  let showHint = false;
  let held = false;

  $: nextMode = simpleMode ? 'Pro' : $t('interface_mode.normal');
  $: hint = $t('interface_mode.hold').replace('{mode}', nextMode);

  function explain() {
    showHint = true;
    clearTimeout(hintTimer);
    hintTimer = setTimeout(() => { showHint = false; }, 3600);
  }
  function cancel() {
    clearTimeout(timeout);
    source = null;
  }
  function start(input) {
    if (disabled || source !== null) return;
    held = false;
    showHint = false;
    source = input;
    timeout = setTimeout(() => {
      held = true;
      cancel();
      dispatch('switch');
    }, holdMs);
  }
  function pointerDown(event) {
    if (!event.isPrimary || event.button !== 0 || disabled) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    start(event.pointerId);
  }
  function pointerMove(event) {
    if (source !== event.pointerId) return;
    const r = event.currentTarget.getBoundingClientRect();
    if (event.clientX < r.left || event.clientX > r.right || event.clientY < r.top || event.clientY > r.bottom) cancel();
  }
  function pointerEnd(event) {
    if (source === event.pointerId) cancel();
  }
  function activateKey(event) {
    if (event.key !== ' ' && event.key !== 'Enter') return;
    event.preventDefault();
    if (event.type === 'keydown') {
      if (!event.repeat) start(event.key);
    } else if (source === event.key) {
      cancel();
      explain();
    }
  }
  onDestroy(() => { cancel(); clearTimeout(hintTimer); });
</script>

<svelte:window on:blur={cancel} />
<svelte:document on:visibilitychange={() => { if (document.hidden) cancel(); }} />
<div class="mode-control">
  <button type="button" class="btn btn-secondary" class:holding={source !== null}
    data-testid="interface-mode" data-mode={simpleMode ? 'normal' : 'pro'} {disabled}
    aria-describedby="interface-mode-help" title={hint}
    on:pointerdown={pointerDown} on:pointermove={pointerMove} on:pointerup={pointerEnd}
    on:pointercancel={pointerEnd} on:lostpointercapture={pointerEnd} on:blur={cancel}
    on:keydown={activateKey} on:keyup={activateKey} on:contextmenu|preventDefault
    on:click={() => { if (!held) explain(); held = false; }}>
    <svg viewBox="0 0 20 20" width="17" height="17" aria-hidden="true">
      <circle class="track" cx="10" cy="10" r="7" />
      <circle class="progress" cx="10" cy="10" r="7" pathLength="100" />
    </svg>
    {simpleMode ? $t('interface_mode.normal') : 'Pro'}
  </button>
  <span id="interface-mode-help" class:shown={showHint} role="status">{hint}</span>
</div>

<style>
  .mode-control { position: relative; }
  button { touch-action: none; user-select: none; white-space: nowrap; }
  circle { fill: none; stroke: currentColor; stroke-width: 2; }
  .track { opacity: .35; }
  .progress { stroke-dasharray: 100; stroke-dashoffset: 100; transform: rotate(-90deg); transform-origin: center; }
  .holding .progress { animation: fill-ring 3s linear forwards; }
  @keyframes fill-ring { to { stroke-dashoffset: 0; } }
  #interface-mode-help:not(.shown) { position: absolute; width: 1px; height: 1px; padding: 0; overflow: hidden; clip-path: inset(50%); }
  .shown { position: absolute; top: calc(100% + .4rem); right: 0; z-index: 20; width: max-content;
    max-width: min(22rem, 80vw); background: var(--bg-elevated); color: var(--text);
    padding: .6rem .8rem; border: 1px solid currentColor; border-radius: .4rem; }
</style>
