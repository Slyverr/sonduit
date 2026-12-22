<script>
  import { onMount } from 'svelte';
  import { Radio, MonitorSmartphone, Settings } from 'lucide-svelte';
  import AppShell from '$lib/components/layout/AppShell.svelte';
  import AppHeader from '$lib/components/layout/AppHeader.svelte';
  import BottomNav from '$lib/components/layout/BottomNav.svelte';
  import Page from '$lib/components/layout/Page.svelte';
  import OverviewView from './views/desktop/OverviewView.svelte';
  import DevicesView from './views/desktop/DevicesView.svelte';
  import SettingsView from './views/SettingsView.svelte';
  import { host } from '$lib/desktop/host.svelte.js';
  import { poll } from '$lib/poll.js';

  const tabs = [
    { id: 'main', label: 'nav.live', icon: Radio },
    { id: 'devices', label: 'nav.devices', icon: MonitorSmartphone },
    { id: 'settings', label: 'nav.settings', icon: Settings },
  ];
  let activeTab = $state('main');

  // Fast only while the microphone meters are on screen.
  onMount(() =>
    poll(
      () => host.refresh(),
      () =>
        activeTab === 'devices' && document.visibilityState === 'visible' && host.devices.some((d) => d.status === 'connected')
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
      <OverviewView onOpenDevices={() => (activeTab = 'devices')} />
    {:else if activeTab === 'devices'}
      <DevicesView />
    {:else}
      <SettingsView desktop />
    {/if}
  </Page>

  {#snippet footer()}
    <BottomNav {tabs} active={activeTab} onselect={(id) => (activeTab = id)} desktop />
  {/snippet}
</AppShell>
