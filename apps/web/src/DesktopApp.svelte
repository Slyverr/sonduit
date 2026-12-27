<script>
  import { onMount } from 'svelte';
  import { t } from 'svelte-i18n';
  import { Radio, MonitorSmartphone, Plus, Settings } from 'lucide-svelte';
  import AppShell from '$lib/components/layout/AppShell.svelte';
  import AppHeader from '$lib/components/layout/AppHeader.svelte';
  import BottomNav from '$lib/components/layout/BottomNav.svelte';
  import Page from '$lib/components/layout/Page.svelte';
  import Fab from '$lib/components/ui/Fab.svelte';
  import OverviewView from './views/desktop/OverviewView.svelte';
  import DevicesView from './views/desktop/DevicesView.svelte';
  import PictureDialog from './modals/PictureDialog.svelte';
  import RenameDialog from './modals/RenameDialog.svelte';
  import SettingsView from './views/SettingsView.svelte';
  import { messages } from '$lib/messages.svelte.js';
  import { host } from '$lib/desktop/host.svelte.js';
  import { pairing } from '$lib/desktop/pairing.svelte.js';
  import { poll } from '$lib/poll.js';

  const tabs = [
    { id: 'main', label: 'nav.live', icon: Radio },
    { id: 'devices', label: 'nav.devices', icon: MonitorSmartphone },
    { id: 'settings', label: 'nav.settings', icon: Settings },
  ];
  let activeTab = $state('main');

  const connected = $derived(host.devices.some((d) => d.status === 'connected'));

  function pair() {
    activeTab = 'devices';
    pairing.start();
  }

  $effect(() => {
    const paired = pairing.paired && $t('devices.pairedHint', { values: { name: pairing.paired } });
    messages.say('host', host.error ? [{ tone: 'danger', text: host.error }] : []);
    messages.say('pairing', [
      ...(paired ? [{ tone: 'info', text: paired, brief: true }] : []),
      ...(pairing.error ? [{ tone: 'danger', text: pairing.error }] : []),
    ]);
  });

  // Fast only while the microphone meters are on screen.
  onMount(() =>
    poll(
      () => host.refresh(),
      () =>
        activeTab !== 'settings' && document.visibilityState === 'visible' && connected
          ? 150
          : 2000
    )
  );
</script>

<AppShell resetKey={activeTab} desktop>
  {#snippet header()}
    <AppHeader />
  {/snippet}

  <Page key={activeTab}>
    {#if activeTab === 'main'}
      <OverviewView onOpenDevices={() => (activeTab = 'devices')} onPair={pair} />
    {:else if activeTab === 'devices'}
      <DevicesView />
    {:else}
      <SettingsView desktop />
    {/if}
  </Page>

  {#snippet overlay()}
    {#if activeTab === 'main' && connected}
      <Fab onclick={pair} aria-label={$t('devices.pairIdleTitle')} title={$t('devices.pairIdleTitle')}>
        <Plus class="w-6 h-6" />
      </Fab>
    {/if}
  {/snippet}

  {#snippet footer()}
    <BottomNav {tabs} active={activeTab} onselect={(id) => (activeTab = id)} desktop />
  {/snippet}
</AppShell>
<RenameDialog />
<PictureDialog />
