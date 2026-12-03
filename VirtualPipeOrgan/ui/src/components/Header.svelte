<script>
  import { createEventDispatcher } from 'svelte';
  import { t } from '../lib/i18n.js';
  import InterfaceModeButton from './InterfaceModeButton.svelte';

  export let organName = null;
  export let organLoaded = false;
  export let status = {};
  export let activeView = 'orgel';
  // Audio-uitvoerprofielen (speakers/hoofdtelefoon) voor de snelle wissel.
  export let audioProfiles = { speakers: null, headphones: null, active: null };
  export let audioProfileSwitching = false;
  // Secundaire modus (extra registerscherm): toont een "balk verbergen"-knop;
  // de betekenis van de overige knoppen wordt door de shell (PanelApp) bepaald.
  export let secondary = false;
  // Tabs tonen. Bewust los van organLoaded: zonder geladen orgel moeten Orgel
  // (= de bibliotheek) en Algemene Instellingen bereikbaar blijven, anders is
  // er vanuit de instellingen geen weg terug naar het startscherm.
  export let showTabs = false;
  export let simpleMode = false;
  export let modeBusy = false;

  const dispatch = createEventDispatcher();

  function adjacentTab(event) {
    let next;
    if (event.key === 'ArrowLeft') next = event.currentTarget.previousElementSibling;
    if (event.key === 'ArrowRight') next = event.currentTarget.nextElementSibling;
    if (next?.getAttribute('role') !== 'tab') return;
    event.preventDefault();
    next.focus();
    next.click();
  }

  $: onHeadphones = audioProfiles?.active === 'headphones';
  // Twee heldere standen (0.7.3): Hoofdtelefoon of Speakers — nooit een derde
  // "profielloos" label. Alles wat geen hoofdtelefoon is, toont "Speakers".
  $: profileLabel = onHeadphones ? $t('settings.audio_profile_headphones') : $t('settings.audio_profile_speakers');
</script>

<header class="header">
  <div class="header-brand">
    <div class="nameplate">
      <div class="nameplate-inner">
        <span class="nameplate-title">JM-Orgue</span>
      </div>
    </div>
  </div>

  {#if showTabs}
    <div class="header-center">
      {#if organLoaded && organName}
        <div class="header-organ-name">
          <span>{organName}</span>
          <button class="btn btn-ghost btn-icon btn-icon-sm" on:click={() => dispatch('closeOrgan')} title={$t('header.close_organ')}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M18 6L6 18M6 6l12 12"/>
            </svg>
          </button>
        </div>
      {/if}
      <div class="header-tabs" role="tablist" aria-label={$t('nav.orgel')}>
        <button
          class="header-tab"
          class:active={activeView === 'orgel'}
          on:click={() => dispatch('setView', 'orgel')}
          on:keydown={adjacentTab}
          role="tab"
          aria-selected={activeView === 'orgel'}
          tabindex={activeView === 'orgel' ? 0 : -1}
          title="F1"
        >{$t('nav.orgel')}</button>
        {#if simpleMode}
          <button type="button" class="header-tab" class:active={activeView === 'basisinstellingen'}
            on:click={() => dispatch('setView', 'basisinstellingen')}
            on:keydown={adjacentTab}
            role="tab" aria-selected={activeView === 'basisinstellingen'}
            tabindex={activeView === 'basisinstellingen' ? 0 : -1} title="F2">
            <span aria-hidden="true">⚙</span> {$t('interface_mode.basic')}
          </button>
        {:else}
        {#if organLoaded}
          <!-- Orgel-Instellingen heeft zonder geladen orgel niets om in te
               stellen; de tab verdwijnt dan uit de rij. -->
          <button
            class="header-tab"
            class:active={activeView === 'orgel-instellingen'}
            on:click={() => dispatch('setView', 'orgel-instellingen')}
            on:keydown={adjacentTab}
            role="tab"
            aria-selected={activeView === 'orgel-instellingen'}
            tabindex={activeView === 'orgel-instellingen' ? 0 : -1}
            title="F2"
          >{$t('nav.orgel_instellingen')}</button>
        {/if}
        {#if organLoaded && !secondary}
          <button
            class="header-tab"
            class:active={activeView === 'consolebouwer'}
            on:click={() => dispatch('setView', 'consolebouwer')}
            on:keydown={adjacentTab}
            role="tab"
            aria-selected={activeView === 'consolebouwer'}
            tabindex={activeView === 'consolebouwer' ? 0 : -1}
            title="F4"
          >{$t('nav.console_builder')}</button>
        {/if}
        {#if !secondary}
          <button class="header-tab" class:active={activeView === 'orgelbouwer'}
            on:click={() => dispatch('setView', 'orgelbouwer')}
            on:keydown={adjacentTab}
            role="tab" aria-selected={activeView === 'orgelbouwer'} tabindex={activeView === 'orgelbouwer' ? 0 : -1} title="F5"
          >{$t('nav.organ_builder')}</button>
        {/if}
        <button
          class="header-tab"
          class:active={activeView === 'algemene-instellingen'}
          on:click={() => dispatch('setView', 'algemene-instellingen')}
          on:keydown={adjacentTab}
          role="tab"
          aria-selected={activeView === 'algemene-instellingen'}
          tabindex={activeView === 'algemene-instellingen' ? 0 : -1}
          title="F3"
        >{$t('nav.algemene_instellingen')}</button>
        {/if}
      </div>
    </div>
  {/if}

  <div class="header-controls">
    <!-- Snelle wissel speakers ↔ hoofdtelefoon (altijd zichtbaar: 0.7.3) -->
    <button
        class="btn btn-secondary"
        disabled={audioProfileSwitching}
        on:click={() => dispatch('toggleAudioProfile')}
        title={onHeadphones ? $t('settings.audio_switch_to_speakers') : $t('settings.audio_switch_to_headphones')}
      >
        {#if audioProfileSwitching}
          <span class="learning-indicator"></span>
        {:else if onHeadphones}
          <!-- hoofdtelefoon-icoon: actief profiel -->
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M3 18v-6a9 9 0 0 1 18 0v6"/>
            <path d="M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z"/>
          </svg>
        {:else}
          <!-- speaker-icoon: actief profiel -->
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/>
            <path d="M15.54 8.46a5 5 0 0 1 0 7.07M19.07 4.93a10 10 0 0 1 0 14.14"/>
          </svg>
        {/if}
        {profileLabel}
        {#if !simpleMode && status?.outputEqEnabled}
          <!-- EQ-badge (0.7.78): de uitgangscorrectie van dit profiel staat aan. -->
          <span class="eq-badge" title={$t('eq.badge_title').replace('{name}', status.outputEqName || $t('eq.badge_own'))}>EQ</span>
        {/if}
      </button>
    <!-- Stop-knop vervallen (0.8.90): de motor-sleutel op het orgelscherm is
         dé aan/uit. Start blijft alleen als de audio níet loopt (na een
         apparaatfout). -->
    {#if !status.audioRunning}
      <button class="btn btn-primary" on:click={() => dispatch('startAudio')}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor">
          <polygon points="6,4 20,12 6,20"/>
        </svg>
        {$t('header.start')}
      </button>
    {/if}
    {#if secondary}
      <!-- Hoofdbalk verbergen op dit extra scherm (keuze wordt per scherm onthouden) -->
      <button
        class="btn btn-ghost btn-icon btn-icon-sm"
        on:click={() => dispatch('toggleHeader')}
        title={$t('header.hide_bar_title')}
        aria-label={$t('header.hide_bar')}
      >
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <polyline points="18 15 12 9 6 15"/>
        </svg>
      </button>
    {:else}
      <InterfaceModeButton {simpleMode} disabled={modeBusy} on:switch={() => dispatch('switchInterfaceMode')} />
    {/if}
  </div>
</header>
