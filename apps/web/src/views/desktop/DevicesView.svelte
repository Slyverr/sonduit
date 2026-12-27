<script>
  import { t } from 'svelte-i18n';
  import { AlertCircle, Plus } from 'lucide-svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import Notice from '$lib/components/ui/Notice.svelte';
  import PairingCard from './PairingCard.svelte';
  import DeviceCard from './DeviceCard.svelte';
  import { host } from '$lib/desktop/host.svelte.js';
  import { pairing } from '$lib/desktop/pairing.svelte.js';
  import { reveal } from '$lib/motion.js';
</script>

<!-- One column at any width: a device's controls need the room. -->
<div class="stack-column">
  <div class="flex items-center justify-between gap-3">
    <span class="t-section px-1">{$t('desktop.pairedDevices')}</span>
    <Button size="sm" onclick={() => pairing.start()} disabled={host.health === null || Boolean(pairing.session)}>
      <Plus class="w-4 h-4" />
      {$t('devices.pairIdleTitle')}
    </Button>
  </div>

  <!-- Its PIN and the list are the host's: without one there is nothing true to show. -->
  {#if host.health}
    <PairingCard />
  {/if}
  {#if host.error}
    <Notice tone="danger" icon={AlertCircle}>{host.error}</Notice>
  {/if}

  {#each host.devices as device (device.id)}
    <div transition:reveal>
      <DeviceCard {device} />
    </div>
  {:else}
    <Card class="empty">
      <div class="t-title">{$t(host.health ? 'devices.noPaired' : 'desktop.hostOffline')}</div>
      <p class="t-sub">{$t(host.health ? 'devices.noPairedHint' : 'desktop.waiting')}</p>
    </Card>
  {/each}
</div>
