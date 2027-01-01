<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { t } from 'svelte-i18n';
  import { Radio, MonitorSmartphone, Settings, SlidersHorizontal, Plus } from '@lucide/svelte';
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
  import ConnectDialog from './modals/ConnectDialog.svelte';
  import PairSheet from './modals/PairSheet.svelte';
  import { createBackStack } from '$lib/back.ts';
  import { messages } from '$lib/messages.svelte.ts';
  import { link } from '$lib/phone/link.svelte.ts';
  import { linkNotice, playerNotice, showsMedia } from '$lib/phone/view.ts';
  import { hideLink, setQuickConnect, showLink, takePairLink, takeQuickConnect } from '$lib/native.ts';
  import { parsePairLink } from '$lib/pairlink.ts';
  import { ui } from '$lib/ui.svelte.ts';

  const tabs = [
    { id: 'main', label: 'nav.live', icon: Radio },
    { id: 'devices', label: 'nav.devices', icon: MonitorSmartphone },
    { id: 'audio', label: 'nav.audio', icon: SlidersHorizontal },
    { id: 'settings', label: 'nav.settings', icon: Settings },
  ];
  let activeTab = $state('main');

  const overlayOpen = $derived(ui.support || ui.pairSheet || ui.forget !== null || link.asked);

  // Back closes a sheet or dialog first, then returns to the first tab, then leaves the app.
  const back = createBackStack(history, () => {
    if (link.asked) link.asked = false;
    else if (ui.forget) ui.forget = null;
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
    const id = takeQuickConnect();
    if (id === null) return;
    if (id) link.connectTo(id);
    else link.connect();
  }

  onMount(() => {
    openPairLink();
    const stop = link.start();
    quickConnect();
    // The notification's buttons and Android's audio callbacks arrive as custom window events.
    const on = <K extends keyof WindowEventMap>(name: K, fn: (event: WindowEventMap[K]) => void) => {
      window.addEventListener(name, fn);
      return () => window.removeEventListener(name, fn);
    };
    const off = [
      on('sonduit:disconnect' as keyof WindowEventMap, () => link.disconnect()),
      on('sonduit:toggle' as keyof WindowEventMap, (e) => link.toggle((e as CustomEvent<'mic' | 'speaker'>).detail)),
      on('sonduit:look' as keyof WindowEventMap, () => link.look()),
      on('sonduit:media' as keyof WindowEventMap, (e) => link.pressMedia((e as CustomEvent).detail)),
      on('sonduit:pairlink' as keyof WindowEventMap, openPairLink),
      on('sonduit:quickconnect' as keyof WindowEventMap, quickConnect),
      on('sonduit:smartaudio' as keyof WindowEventMap, (e) => link.heard((e as CustomEvent).detail)),
      on('sonduit:headset' as keyof WindowEventMap, (e) => link.headsetChanged((e as CustomEvent).detail)),
      on('sonduit:audioevent' as keyof WindowEventMap, (e) => link.audioEvent((e as CustomEvent<string>).detail)),
    ];
    return () => {
      off.forEach((remove) => remove());
      stop();
    };
  });

  $effect(() => {
    const notice = link.prefs.quickConnect &&
      link.host && {
        title: $t('app.name'),
        text: $t('background.quick', { values: { host: link.host } }),
        connect: $t('common.connect'),
        requests: $t('background.requests'),
        // Filled in there: any of the paired computers may ask.
        ask: $t('live.askTitle', { values: { host: '{host}' } }),
        askBody: $t('background.askBody'),
      };
    setQuickConnect(notice || null, link.state !== 'disconnected');
  });

  $effect(() => {
    const info = [...link.linkNotices, ...(link.status.dismissed ? ['live.dismissedHint'] : [])];
    messages.say('link', [
      ...(link.error ? [{ tone: 'danger' as const, text: link.error }] : []),
      ...info.map((key) => ({ tone: 'info' as const, text: $t(key) })),
    ]);
  });

  // One string, so Android is only told of a change: the status is read many times a second, and it
  // drops updates that come too fast, the one after a button press among them.
  const notification = $derived.by(() => {
    if (link.state === 'disconnected') return '';
    const { text, via, mic, speaker } = linkNotice({
      state: link.state,
      overUsb: link.status.overUsb,
      prefs: link.prefs,
      micBlocked: link.micBlocked,
      speakerBlocked: link.speakerBlocked,
    });
    const button = ({ label, description, ...rest }: typeof mic) => ({
      label: $t(label),
      description: $t(description),
      ...rest,
    });
    const media = playerNotice(link.state, link.status.media);
    return JSON.stringify({
      title: link.host,
      text: link.notices.length ? $t(link.notices[0]) : text ? $t(text) : '',
      header: [link.host, via && $t(via)].filter(Boolean).join(' · '),
      mic: button(mic),
      speaker: button(speaker),
      end: $t('background.end'),
      disconnect: $t('common.disconnect'),
      media: media && {
        ...media,
        title: media.titleKey ? $t(media.titleKey) : media.title,
        subtitle: media.subtitleKey ? $t(media.subtitleKey) : media.subtitle,
        previous: $t('dock.previous'),
        playPause: $t(media.playing ? 'dock.pause' : 'dock.play'),
        next: $t('dock.next'),
      },
    });
  });
  // Apart from the rest: a cover is large, and the string above is rebuilt on every look at the link.
  const art = $derived(
    link.state === 'connected' && link.status.media?.canSee ? (link.status.media.track?.art ?? '') : ''
  );
  $effect(() => {
    if (!notification) return hideLink();
    showLink({ ...JSON.parse(notification), art });
  });

  const smartAudio = $derived(link.status.running && link.prefs.smartAudio);
  $effect(() => {
    const on = smartAudio;
    untrack(() => link.watchSmartAudio(on));
  });
</script>

<svelte:window onpopstate={back.popped} />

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
    {#if showsMedia(link.state, link.status.media) && link.status.media}
      <MediaDock media={link.status.media} onAction={(action) => link.pressMedia(action)} />
    {/if}
    <BottomNav
      {tabs}
      active={activeTab}
      onselect={(id: string) => (activeTab = id)}
      badge={link.state === 'connected' ? 'devices' : ''}
    />
  {/snippet}
</AppShell>

<PairSheet />
<ConnectDialog />
