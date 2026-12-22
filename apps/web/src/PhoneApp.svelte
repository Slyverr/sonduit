<script>
  import { onMount, untrack } from 'svelte';
  import { t } from 'svelte-i18n';
  import { Radio, MonitorSmartphone, Settings, SlidersHorizontal, Plus } from 'lucide-svelte';
  import AppShell from '$lib/components/layout/AppShell.svelte';
  import AppHeader from '$lib/components/layout/AppHeader.svelte';
  import BottomNav from '$lib/components/layout/BottomNav.svelte';
  import Page from '$lib/components/layout/Page.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import Fab from '$lib/components/ui/Fab.svelte';
  import SettingRow from '$lib/components/ui/SettingRow.svelte';
  import Switch from '$lib/components/ui/Switch.svelte';
  import MediaDock from '$lib/components/MediaDock.svelte';
  import AudioView from './views/phone/AudioView.svelte';
  import LiveView from './views/phone/LiveView.svelte';
  import DevicesView from './views/phone/DevicesView.svelte';
  import SettingsView from './views/SettingsView.svelte';
  import PairSheet from './modals/PairSheet.svelte';
  import { createBackStack } from '$lib/back.js';
  import { link } from '$lib/phone/link.svelte.js';
  import { showsMedia } from '$lib/phone/view.js';
  import {
    hideLink,
    hideQuickConnect,
    showLink,
    showQuickConnect,
    takePairLink,
    takeQuickConnect,
  } from '$lib/native.js';
  import { parsePairLink } from '$lib/pairlink.js';
  import { ui } from '$lib/ui.svelte.js';

  const tabs = [
    { id: 'main', label: 'nav.live', icon: Radio },
    { id: 'devices', label: 'nav.devices', icon: MonitorSmartphone },
    { id: 'audio', label: 'nav.audio', icon: SlidersHorizontal },
    { id: 'settings', label: 'nav.settings', icon: Settings },
  ];
  let activeTab = $state('main');

  const overlayOpen = $derived(ui.support || ui.pairSheet || ui.forget !== null);

  // Back closes a sheet or dialog first, then returns to the first tab, then leaves the app.
  const back = createBackStack(history, () => {
    if (ui.forget) ui.forget = null;
    else if (ui.support || ui.pairSheet) ui.support = ui.pairSheet = false;
    else activeTab = 'main';
  });
  $effect(() => {
    const open = Number(activeTab !== 'main') + Number(overlayOpen);
    untrack(() => back.sync(open));
  });

  /** Fills in the pairing form from a scanned code; pairing itself still takes a tap. */
  function openPairLink() {
    const code = parsePairLink(takePairLink());
    if (!code) return;
    activeTab = 'devices';
    ui.pairCode = code;
    ui.pairSheet = true;
  }

  function quickConnect() {
    if (takeQuickConnect()) link.connect();
  }

  onMount(() => {
    openPairLink();
    const stop = link.start();
    quickConnect();
    return stop;
  });

  $effect(() => {
    if (!link.prefs.quickConnect || !link.host || link.state !== 'disconnected') return hideQuickConnect();
    const text = $t('background.quick', { values: { host: link.host } });
    showQuickConnect($t('app.name'), text, $t('common.connect'));
  });

  $effect(() => {
    if (link.state === 'disconnected') return hideLink();
    const values = { values: { host: link.host } };
    const state =
      link.state === 'connected' ? $t('background.connected', values) : $t('background.connecting', values);
    const text = link.notices.length ? $t(link.notices[0]) : state;
    showLink($t('app.name'), text, $t('common.disconnect'));
  });

  const smartAudio = $derived(link.status.running && link.prefs.smartAudio);
  $effect(() => {
    const on = smartAudio;
    untrack(() => link.watchSmartAudio(on));
  });
</script>

<!-- The notification's disconnect button. -->
<svelte:window
  onpopstate={back.popped}
  onsonduit:disconnect={() => link.disconnect()}
  onsonduit:pairlink={openPairLink}
  onsonduit:quickconnect={quickConnect}
  onsonduit:smartaudio={(event) => link.heard(event.detail)}
  onsonduit:audioevent={(event) => link.audioEvent(event.detail)}
/>

<AppShell resetKey={activeTab} rail>
  {#snippet header()}
    <AppHeader live={link.state === 'connected'} />
  {/snippet}

  <Page key={activeTab}>
    {#if activeTab === 'main'}
      <LiveView onOpenDevices={() => (activeTab = 'devices')} />
    {:else if activeTab === 'devices'}
      <DevicesView />
    {:else if activeTab === 'audio'}
      <AudioView />
    {:else}
      <SettingsView>
        <Card class="card-list">
          <SettingRow toggle title={$t('settings.meters')} desc={$t('settings.metersDesc')}>
            <Switch bind:checked={link.prefs.meters} onCheckedChange={() => link.apply()} />
          </SettingRow>
          <SettingRow toggle title={$t('settings.quickConnect')} desc={$t('settings.quickConnectDesc')}>
            <Switch bind:checked={link.prefs.quickConnect} onCheckedChange={() => link.apply()} />
          </SettingRow>
        </Card>
      </SettingsView>
    {/if}
  </Page>

  {#snippet overlay()}
    <!-- Floating UI lives here, outside the transformed page wrapper (see AppShell). -->
    <!-- With computers in the list the button sits under them, clear of the media dock. -->
    {#if activeTab === 'devices' && link.host === null}
      <Fab
        onclick={() => (ui.pairSheet = true)}
        aria-label={$t('devices.pairSheetTitle')}
        title={$t('devices.pairSheetTitle')}
      >
        <Plus class="w-6 h-6" />
      </Fab>
    {/if}
  {/snippet}

  {#snippet footer()}
    {#if showsMedia(link.state, link.status.media)}
      <MediaDock media={link.status.media} onAction={(action) => link.pressMedia(action)} />
    {/if}
    <BottomNav
      {tabs}
      active={activeTab}
      onselect={(id) => (activeTab = id)}
      badge={link.state === 'connected' ? 'devices' : ''}
    />
  {/snippet}
</AppShell>

<PairSheet />
