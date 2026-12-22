<script>
  import { t } from 'svelte-i18n';
  import { AlertCircle } from 'lucide-svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import Notice from '$lib/components/ui/Notice.svelte';
  import PairingCard from './PairingCard.svelte';
  import DeviceCard from './DeviceCard.svelte';
  import { host } from '$lib/desktop/host.svelte.js';
</script>

<div class="stack">
  <div class="flex flex-col gap-2">
    <PairingCard />
    {#if host.error}
      <Notice tone="danger" icon={AlertCircle}>{host.error}</Notice>
    {/if}
  </div>

  <div class="stack-column">
    {#each host.devices as device (device.id)}
      <DeviceCard {device} />
    {:else}
      <Card class="empty">
        <div class="t-title">{$t('devices.noPaired')}</div>
        <p class="t-sub">{$t('devices.noPairedHint')}</p>
      </Card>
    {/each}
  </div>
</div>
