<script lang="ts">
  import { t } from 'svelte-i18n';
  import { Heart } from '@lucide/svelte';
  import { ui } from '$lib/ui.svelte.ts';
  import logo from '../../../assets/sonduit-logo.svg';

  // Bottom tab bar, or a side rail on a sideways phone and a wide window (styles/layout.css). It is a
  // normal flow item and publishes its height as --nav-h so floating buttons can sit just above it.
  // `badge` is the id of the tab that carries the "connected" dot.
  let { tabs, active, onselect, desktop = false, badge = '' } = $props();

  let height = $state(0);
  $effect(() => {
    if (height > 0) document.documentElement.style.setProperty('--nav-h', `${height}px`);
  });
</script>

<nav bind:clientHeight={height} class="nav-bar">
  <div class="rail-only rail-brand">
    <img src={logo} alt={desktop ? '' : $t('app.name')} class="w-7 h-7 object-contain" />
    {#if desktop}
      <span class="t-heading">{$t('app.name')}</span>
    {/if}
  </div>
  <div class={['sonduit-shell grid grid-flow-col auto-cols-fr gap-1', desktop && 'is-desktop']}>
    {#each tabs as tab (tab.id)}
      <button onclick={() => onselect(tab.id)} class="nav-item active:scale-[0.96]" data-active={active === tab.id}>
        <div class="nav-pill">
          <span class="nav-icon">
            <tab.icon class="w-4 h-4" />
            {#if badge === tab.id}
              <span class="nav-badge"></span>
            {/if}
          </span>
        </div>
        <span>{$t(tab.label)}</span>
      </button>
    {/each}
  </div>
  <div class="rail-only rail-foot">
    <button
      class="nav-item active:scale-[0.96]"
      aria-label={$t('modals.supportTitle')}
      onclick={() => (ui.support = true)}
    >
      <span class="nav-pill"><Heart class="w-4 h-4 fill-current text-destructive" /></span>
      {#if desktop}
        <span>{$t('app.support')}</span>
      {/if}
    </button>
  </div>
</nav>
