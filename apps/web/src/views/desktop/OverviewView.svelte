<script>
  import { t } from 'svelte-i18n';
  import { AlertCircle, ChevronRight, Info, Monitor, Play, Plus, ShieldCheck, Smartphone } from 'lucide-svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import IconTile from '$lib/components/ui/IconTile.svelte';
  import Notice from '$lib/components/ui/Notice.svelte';
  import StatusDot from '$lib/components/ui/StatusDot.svelte';
  import DeviceCard from './DeviceCard.svelte';
  import { host } from '$lib/desktop/host.svelte.js';
  import { reveal } from '$lib/motion.js';
  import * as shell from '$lib/shell.js';

  let { onOpenDevices, onPair } = $props();

  const ok = $derived(host.health !== null);
  const connected = $derived(host.devices.filter((d) => d.status === 'connected'));
  // Only for those who use a phone's mic: the sound needs no cable.
  const needsCable = $derived(host.health?.setup?.noCable && host.devices.some((d) => d.allowMic));
  const summary = $derived(
    host.devices.length > 0
      ? $t('desktop.nPairedOffline', { values: { n: host.devices.length } })
      : $t('desktop.nonePaired')
  );

  let starting = $state(false);
  let failed = $state(false);

  async function start() {
    starting = true;
    failed = false;
    try {
      await shell.startHost();
      await host.refresh();
    } catch {
      failed = true;
    }
    starting = false;
  }
</script>

<div class="stack-column {connected.length > 0 ? 'has-fab' : ''}">
  <div class="stack">
    <!-- A connected phone's own card says that all is well, and the corner button pairs another. -->
    {#if connected.length === 0}
      <Card class="card-pad">
        <div class="row-main">
          <IconTile icon={Monitor} tone={ok ? 'success' : 'warning'} size="lg" ring={ok} />
          <div class="text-stack">
            <div class="t-heading truncate">{ok ? $t('desktop.hostActive') : $t('desktop.hostOffline')}</div>
            <div class="flex items-center gap-2 t-sub">
              {#if ok}
                <ShieldCheck class="w-3.5 h-3.5 text-success" />
                <span class="truncate">{$t('desktop.e2e')}</span>
              {:else}
                <StatusDot tone="warning" />
                <span class="truncate">{$t('desktop.waiting')}</span>
              {/if}
            </div>
          </div>
        </div>

        {#if ok}
          <Button size="lg" class="w-full" onclick={onPair}>
            <Plus class="w-4 h-4" />
            {$t('devices.pairIdleTitle')}
          </Button>
        {:else}
          <Button size="lg" class="w-full" onclick={start} disabled={starting}>
            <Play class="w-4 h-4" />
            {$t('desktop.start')}
          </Button>
          <!-- What to run by hand, to see why it would not start. -->
          {#if failed}
            <div class="notice flex flex-col gap-1" transition:reveal>
              {$t('desktop.startService')}
              <code class="block font-mono font-semibold" dir="ltr">sonduit serve</code>
            </div>
          {/if}
        {/if}
      </Card>
    {/if}

    {#if host.health?.setup?.cableIsOutput}
      <Notice tone="warning" icon={AlertCircle}>{$t('desktop.cableOutputHint')}</Notice>
    {/if}

    {#if needsCable}
      <Notice tone="info" icon={Info}>
        {$t('desktop.noCableHint')}
        <a class="font-semibold underline" href="https://vb-audio.com/Cable/">{$t('desktop.getCable')}</a>
      </Notice>
    {/if}

    {#if host.error}
      <Notice tone="danger" icon={AlertCircle}>{host.error}</Notice>
    {/if}

    {#if ok}
      {#each connected as device (device.id)}
        <div in:reveal>
          <DeviceCard {device} live />
        </div>
      {:else}
        <Card class="card-list">
          <button onclick={onOpenDevices} class="row row-press">
            <div class="row-main">
              <IconTile icon={Smartphone} />
              <div class="text-stack">
                <div class="t-title">{$t('desktop.pairedDevices')}</div>
                <div class="t-sub tabular">{summary}</div>
              </div>
            </div>
            <ChevronRight class="w-4 h-4 text-muted-foreground shrink-0 rtl:rotate-180" />
          </button>
        </Card>
      {/each}
    {/if}
  </div>

  <!-- In a wide window the corner is far away, so the button follows the phones instead. -->
  {#if connected.length > 0}
    <div class="rail-only justify-end">
      <Button onclick={onPair}>
        <Plus class="w-4 h-4" />
        {$t('devices.pairIdleTitle')}
      </Button>
    </div>
  {/if}
</div>
