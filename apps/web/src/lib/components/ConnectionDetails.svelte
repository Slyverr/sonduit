<script lang="ts">
  // Measured link quality and where the delay of each direction goes. Reference data, not a
  // setting: closed by default, after the settings it informs.
  import { t } from 'svelte-i18n';
  import { ChevronDown } from '@lucide/svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import StatusDot from '$lib/components/ui/StatusDot.svelte';
  import { linkTone } from '$lib/linktone.ts';
  import { reveal } from '$lib/motion.ts';
  import type { LinkStats } from '$lib/shell.ts';

  let { link }: { link: LinkStats } = $props();
  let open = $state(false);

  const ms = (v: number | undefined) => $t('diag.ms', { values: { v: v ?? 0 } });
  const stats = $derived([
    { id: 'rtt', label: $t('diag.rtt'), value: ms(link.rttMs) },
    { id: 'jitter', label: $t('diag.jitter'), value: ms(link.jitterMs) },
    { id: 'loss', label: $t('diag.loss'), value: $t('diag.pct', { values: { v: link.lossPct } }) },
    { id: 'underruns', label: $t('diag.underruns'), value: String(link.underruns ?? 0) },
  ]);
  const paths = $derived([
    { id: 'speaker', label: $t('diag.speaker'), total: link.speakerMs ?? 0, legs: link.speakerLegs ?? [] },
    { id: 'mic', label: $t('diag.mic'), total: link.micMs ?? 0, legs: link.micLegs ?? [] },
  ]);
  const legName = $derived<Record<string, string>>({
    capture: $t('diag.capture'),
    network: $t('diag.network'),
    buffer: $t('diag.buffer'),
    device: $t('diag.device'),
    packetize: $t('diag.packetize'),
    pipeline: $t('diag.pipeline'),
  });
</script>

<Card>
  <button class="row row-press" aria-expanded={open} onclick={() => (open = !open)}>
    <div class="row-main">
      <StatusDot tone={linkTone(link)} />
      <span class="text-sm font-medium truncate">{$t('diag.title')}</span>
    </div>
    <div class="row-main shrink-0">
      <span class="t-mono t-sub">{ms(link.rttMs)}</span>
      <ChevronDown class="w-4 h-4 text-muted-foreground transition-transform duration-200 {open ? 'rotate-180' : ''}" />
    </div>
  </button>

  {#if open}
    <div class="flex flex-col gap-4 p-4 border-t border-border" transition:reveal>
      <div class="grid grid-cols-2 gap-4">
        {#each stats as stat (stat.id)}
          <div class="text-stack">
            <span class="t-caption">{stat.label}</span>
            <span class="t-mono text-sm">{stat.value}</span>
          </div>
        {/each}
      </div>
      {#each paths as path (path.id)}
        <div class="text-stack">
          <div class="flex items-center justify-between gap-3">
            <span class="t-caption">{path.label}</span>
            <span class="t-mono text-sm">{ms(path.total)}</span>
          </div>
          <!-- Every leg keeps its place, also at zero: the numbers change all the time, the card must not. -->
          <div class="grid grid-cols-2 gap-x-4 gap-y-1">
            {#each path.legs as leg (leg.name)}
              <div class="flex items-center justify-between gap-2">
                <span class="t-caption truncate">{legName[leg.name]}</span>
                <span class="t-caption t-mono">{leg.ms}</span>
              </div>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  {/if}
</Card>
