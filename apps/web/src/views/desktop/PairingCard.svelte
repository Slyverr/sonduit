<script lang="ts">
  import { onMount } from 'svelte';
  import { t } from 'svelte-i18n';
  import { Check, Copy, X } from '@lucide/svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import { pairing } from '$lib/desktop/pairing.svelte.ts';
  import { DURATION, reveal } from '$lib/motion.ts';
  import { formatHostPort } from '$lib/pairlink.ts';
  import * as shell from '$lib/shell.ts';

  const session = $derived(pairing.session);
  // One tick ahead, so the bar reaches the end as the PIN expires.
  const progress = $derived(session ? Math.max(0, (session.left - 1) / session.expiresIn) : 0);
  let copied = $state('');
  // Audio uses the pairing port plus two.
  let port = $state(0);
  const shown = (address: string) => (port && port !== 8765 ? formatHostPort(address, port) : address);
  onMount(async () => (port = Number(new URL(await shell.hostUrl()).port)));

  async function copy(address: string) {
    await navigator.clipboard.writeText(address);
    copied = address;
    setTimeout(() => (copied = ''), 1500);
  }
</script>

{#if session}
  <div transition:reveal={{ duration: DURATION.slow }}>
    <Card class="card-pad">
      <div class="flex items-start justify-between gap-3">
        <div class="text-stack">
          <div class="t-heading">{$t('devices.enterTitle')}</div>
          <div class="t-sub">{$t('devices.enterHint')}</div>
        </div>
        <Button
          variant="ghost"
          size="icon"
          aria-label={$t('devices.cancelPairing')}
          title={$t('devices.cancelPairing')}
          onclick={() => pairing.stop()}
        >
          <X class="w-4 h-4" />
        </Button>
      </div>

      <div class="flex flex-wrap items-center justify-center gap-6">
        {#if session.code}
          <div class="p-2 bg-white rounded-xl border border-border shrink-0">
            <img src={session.code} alt={$t('devices.codeAlt')} class="w-32 h-32 block" />
          </div>
        {/if}
        <div class="flex flex-col items-center gap-1">
          <span class="t-label">{$t('devices.pin')}</span>
          <span class="text-3xl t-mono font-bold whitespace-nowrap" dir="ltr">
            {session.pin.slice(0, 3)} {session.pin.slice(3)}
          </span>
          <span class="t-caption tabular">{$t('devices.expiresIn', { values: { s: session.left } })}</span>
        </div>
      </div>

      {#each session.addresses as address (address)}
        <div class="flex items-center justify-between gap-3 rounded-xl bg-secondary/60 px-3 py-1">
          <span class="t-label shrink-0">{$t('devices.address')}</span>
          <span class="t-mono text-sm truncate flex-1 text-end" dir="ltr">{shown(address)}</span>
          <Button
            variant="ghost"
            size="icon"
            title={$t('desktop.copyAddr')}
            aria-label={$t('desktop.copyAddr')}
            onclick={() => copy(shown(address))}
          >
            {#if copied === shown(address)}
              <Check class="w-4 h-4 text-success" />
            {:else}
              <Copy class="w-4 h-4" />
            {/if}
          </Button>
        </div>
      {/each}

      {#if port}
        <span class="t-caption">{$t('devices.firewallHint', { values: { tcp: port, udp: port + 2 } })}</span>
      {/if}

      <div class="vu-track">
        <div class="vu-fill drain bg-primary" style:transform="scaleX({progress})"></div>
      </div>
    </Card>
  </div>
{/if}
