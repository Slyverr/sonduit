<script>
  import { t } from 'svelte-i18n';
  import { AlertCircle, Check, Copy, Info, Smartphone, X } from 'lucide-svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import IconTile from '$lib/components/ui/IconTile.svelte';
  import Notice from '$lib/components/ui/Notice.svelte';
  import { host } from '$lib/desktop/host.svelte.js';
  import { pairing } from '$lib/desktop/pairing.svelte.js';

  const session = $derived(pairing.session);
  // One tick ahead, so the bar reaches the end as the PIN expires.
  const progress = $derived(session ? Math.max(0, (session.left - 1) / session.expiresIn) : 0);
  let copied = $state('');

  async function copy(address) {
    await navigator.clipboard.writeText(address);
    copied = address;
    setTimeout(() => (copied = ''), 1500);
  }
</script>

{#if session}
  <Card class="card-pad">
    <div class="flex items-start justify-between gap-3">
      <div class="text-stack">
        <div class="t-heading">{$t('devices.enterTitle')}</div>
        <div class="t-sub">{$t('devices.enterHint')}</div>
      </div>
      <Button variant="ghost" size="icon" aria-label={$t('devices.cancelPairing')} title={$t('devices.cancelPairing')} onclick={() => pairing.stop()}>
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
        <span class="text-3xl t-mono font-bold whitespace-nowrap" dir="ltr">{session.pin.slice(0, 3)} {session.pin.slice(3)}</span>
        <span class="t-caption tabular">{$t('devices.expiresIn', { values: { s: session.left } })}</span>
      </div>
    </div>

    {#each session.addresses as address (address)}
      <div class="flex items-center justify-between gap-3 rounded-xl bg-secondary/60 px-3 py-1">
        <span class="t-label shrink-0">{$t('devices.address')}</span>
        <span class="t-mono text-sm truncate flex-1 text-end" dir="ltr">{address}</span>
        <Button variant="ghost" size="icon" title={$t('desktop.copyAddr')} aria-label={$t('desktop.copyAddr')} onclick={() => copy(address)}>
          {#if copied === address}
            <Check class="w-4 h-4 text-success" />
          {:else}
            <Copy class="w-4 h-4" />
          {/if}
        </Button>
      </div>
    {/each}

    <div class="vu-track">
      <div class="vu-fill drain bg-primary" style:transform="scaleX({progress})"></div>
    </div>
  </Card>
{:else}
  <Card class="card-pad">
    <div class="row p-0">
      <div class="row-main">
        <IconTile icon={Smartphone} tone="primary" size="lg" />
        <div class="text-stack">
          <div class="t-heading truncate">{$t('devices.pairIdleTitle')}</div>
          <div class="t-sub line-clamp-2">{$t('devices.pairIdleBody')}</div>
        </div>
      </div>
      <Button class="shrink-0" onclick={() => pairing.start()} disabled={host.health === null}>
        {$t('common.pair')}
      </Button>
    </div>
  </Card>
{/if}

{#if pairing.paired}
  <Notice tone="info" icon={Info}>{$t('devices.pairedHint', { values: { name: pairing.paired } })}</Notice>
{/if}
{#if pairing.error}
  <Notice tone="danger" icon={AlertCircle}>{pairing.error}</Notice>
{/if}
