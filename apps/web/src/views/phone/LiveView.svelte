<script lang="ts">
  import { t } from 'svelte-i18n';
  import { slide } from 'svelte/transition';
  import {
    Bluetooth,
    ChevronDown,
    ChevronRight,
    Loader2,
    Mic,
    MicOff,
    Monitor,
    Plus,
    ShieldCheck,
    Volume2,
    VolumeX,
  } from '@lucide/svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import ChannelCard from '$lib/components/ui/ChannelCard.svelte';
  import GainSlider from '$lib/components/ui/GainSlider.svelte';
  import IconTile from '$lib/components/ui/IconTile.svelte';
  import InfoPopover from '$lib/components/ui/InfoPopover.svelte';
  import LinkKind from '$lib/components/LinkKind.svelte';
  import MediaDock from '$lib/components/MediaDock.svelte';
  import StatusDot from '$lib/components/ui/StatusDot.svelte';
  import { dur, easing, DURATION } from '$lib/motion.ts';
  import { link } from '$lib/phone/link.svelte.ts';
  import { GAIN_MAX } from '$lib/phone/prefs.ts';
  import { ui } from '$lib/ui.svelte.ts';
  import { meter, rowReason, showsMedia } from '$lib/phone/view.ts';
  import { statusKey, statusTone } from '$lib/utils.ts';

  let { onOpenDevices }: { onOpenDevices: () => void } = $props();

  const connected = $derived(link.state === 'connected');
  const connecting = $derived(link.state === 'connecting');
  const mic = $derived(meter(link.status.microphoneLevel, connected && link.prefs.micEnabled && !link.micBlocked));
  const speaker = $derived(meter(link.status.speakerLevel, connected && link.prefs.spkEnabled && !link.speakerBlocked));
  const apply = () => link.apply();

  function toggleControls() {
    link.prefs.controlsOpen = !link.prefs.controlsOpen;
    apply();
  }
</script>

<div class="stack">
  {#if link.host === null}
    <Card class="card-pad">
      <div class="row-main items-start">
        <IconTile icon={Monitor} tone="primary" size="lg" />
        <div class="text-stack">
          <h2 class="t-heading">{$t('live.pairTitle')}</h2>
          <p class="t-sub leading-relaxed">{$t('live.pairBody')}</p>
        </div>
      </div>
      <Button size="lg" class="w-full" onclick={() => (ui.pairSheet = true)}>
        <Plus class="w-4 h-4" />
        {$t('live.pairCta')}
      </Button>
    </Card>
  {:else if link.host}
    <Card class="card-pad">
      <!-- The whole row opens Devices through a stretched button behind the content; the lock stays its own button on top. -->
      <div class="row p-0 relative group">
        <button
          onclick={onOpenDevices}
          aria-label={link.host}
          class="absolute inset-0 rounded-xl cursor-pointer"
        ></button>
        <div class="row-main pointer-events-none">
          <IconTile
            picture={connecting ? '' : link.picture}
            tone={connected ? 'success' : 'muted'}
            size="lg"
            ring={connected}
          >
            {#if connecting}
              <Loader2 class="w-5 h-5 animate-spin text-primary" />
            {:else}
              <Monitor class="w-5 h-5" />
            {/if}
          </IconTile>
          <div class="text-stack">
            <div class="flex items-center gap-1 min-w-0">
              <span class="t-heading truncate">{link.host}</span>
              <InfoPopover
                label={$t('common.encrypted')}
                title={$t('common.encTitle')}
                body={$t('common.encBody')}
                class="relative pointer-events-auto"
              >
                <ShieldCheck class="w-4 h-4 text-success" />
              </InfoPopover>
            </div>
            <div class="flex items-center gap-2 t-sub whitespace-nowrap">
              <span class="t-status shrink-0" data-tone={statusTone(link.state)}>
                <StatusDot tone={statusTone(link.state)} />
                {$t(statusKey(link.state))}
              </span>
              {#if connected}
                <span class="text-border">·</span>
                <span class="t-mono shrink-0">
                  {$t('live.ms', { values: { v: Math.round(link.status.roundTripMs) } })}
                </span>
                {#if link.status.overUsb != null}
                  <span class="text-border">·</span>
                  <LinkKind usb={link.status.overUsb} />
                {/if}
              {/if}
            </div>
          </div>
        </div>
        <ChevronRight
          class="w-4 h-4 text-muted-foreground group-hover:text-foreground transition shrink-0 pointer-events-none rtl:rotate-180"
        />
      </div>

      <Button
        size="lg"
        variant={link.state === 'disconnected' ? 'default' : 'destructive'}
        class="w-full"
        onclick={() => (link.state === 'disconnected' ? link.connect() : link.disconnect())}
      >
        {connected ? $t('common.disconnect') : connecting ? $t('common.cancel') : $t('common.connect')}
      </Button>
    </Card>

    <Card class="card-list live-channels">
      <ChannelCard
        icon={Mic}
        offIcon={MicOff}
        tone="success"
        title={$t('live.mic')}
        from={$t('live.phone')}
        to={link.host}
        blocked={link.micBlocked ? $t('live.blocked') : ''}
        bind:enabled={link.prefs.micEnabled}
        onToggle={apply}
        {connected}
        meter={link.prefs.meters}
        pct={mic.pct}
        scale={mic.scale}
        paused={link.reasons.mic ? $t(rowReason(link.reasons.mic) ?? '') : ''}
      />

      <ChannelCard
        icon={Volume2}
        offIcon={VolumeX}
        tone="primary"
        title={$t('live.speaker')}
        from={link.host}
        to={$t('live.phone')}
        blocked={link.speakerBlocked ? $t('live.blocked') : ''}
        bind:enabled={link.prefs.spkEnabled}
        onToggle={apply}
        {connected}
        meter={link.prefs.meters}
        pct={speaker.pct}
        scale={speaker.scale}
        paused={link.reasons.speaker ? $t(rowReason(link.reasons.speaker) ?? '') : ''}
      >
        {#snippet hint()}
          {#if link.bluetooth && link.prefs.spkEnabled && !link.speakerBlocked}
            <InfoPopover label={$t('live.btTitle')} title={$t('live.btTitle')} body={$t('live.btBody')}>
              <Bluetooth class="w-4 h-4 text-muted-foreground" />
            </InfoPopover>
          {/if}
        {/snippet}
      </ChannelCard>

      <!-- One shared panel for both volumes: one handle instead of one per channel. -->
      <div class="flex flex-col">
        {#if link.prefs.controlsOpen}
          <div class="p-4 flex flex-col gap-3" transition:slide={{ duration: dur(DURATION.base), easing }}>
            <div class="flex items-center gap-3">
              <Mic class="w-4 h-4 shrink-0 text-success" aria-hidden="true" />
              <div class="flex-1 min-w-0">
                <GainSlider
                  showLabel={false}
                  label={$t('live.gain')}
                  bind:value={link.prefs.micGain}
                  max={GAIN_MAX}
                  color="success"
                  oninput={apply}
                />
              </div>
            </div>
            <div class="flex items-center gap-3">
              <Volume2 class="w-4 h-4 shrink-0 text-primary" aria-hidden="true" />
              <div class="flex-1 min-w-0">
                <GainSlider
                  showLabel={false}
                  label={$t('live.volume')}
                  bind:value={link.prefs.spkGain}
                  max={GAIN_MAX}
                  color="primary"
                  oninput={apply}
                />
              </div>
            </div>
          </div>
        {/if}
        <button
          class="handle {link.prefs.controlsOpen ? '' : 'border-t-0'}"
          aria-expanded={link.prefs.controlsOpen}
          onclick={toggleControls}
        >
          {link.prefs.controlsOpen ? $t('live.hideControls') : $t('live.controls')}
          <ChevronDown
            class="w-4 h-4 transition-transform duration-200 {link.prefs.controlsOpen ? 'rotate-180' : ''}"
          />
        </button>
      </div>
    </Card>

    {#if showsMedia(link.state, link.status.media) && link.status.media}
      <MediaDock inline media={link.status.media} onAction={(action) => link.pressMedia(action)} />
    {/if}
  {/if}
</div>
