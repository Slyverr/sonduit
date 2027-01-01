<script lang="ts">
  import { t } from 'svelte-i18n';
  import { Heart } from '@lucide/svelte';
  import StatusDot from '$lib/components/ui/StatusDot.svelte';
  import { ui } from '$lib/ui.svelte.ts';
  import logo from '../../../assets/sonduit-logo.svg';

  let { live = false } = $props();
</script>

<header class="flex items-center justify-between gap-2">
  <div class="flex items-center gap-2 min-w-0">
    <img src={logo} alt="" class="w-7 h-7 object-contain shrink-0" />
    <span class="font-bold text-[15px] tracking-tight whitespace-nowrap">{$t('app.name')}</span>
  </div>

  <div class="flex items-center gap-2 shrink-0">
    {#if live}
      <span class="pill" data-tone="success">
        <StatusDot tone="success" />
        {$t('app.live')}
      </span>
    {/if}

    <button
      class="pill"
      data-tone="danger"
      title={$t('modals.supportTitle')}
      aria-label={$t('modals.supportTitle')}
      onclick={() => (ui.support = true)}
    >
      <Heart class="w-3 h-3 fill-current" />
      {$t('app.support')}
    </button>
  </div>
</header>
