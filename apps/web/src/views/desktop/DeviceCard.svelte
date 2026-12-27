<script>
  import { t } from 'svelte-i18n';
  import { ChevronDown, Mic, MicOff, Pencil, ShieldCheck, Smartphone, Trash2, Unplug, Volume2, VolumeX } from 'lucide-svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import ChannelCard from '$lib/components/ui/ChannelCard.svelte';
  import GainSlider from '$lib/components/ui/GainSlider.svelte';
  import IconTile from '$lib/components/ui/IconTile.svelte';
  import LinkKind from '$lib/components/LinkKind.svelte';
  import SettingRow from '$lib/components/ui/SettingRow.svelte';
  import Switch from '$lib/components/ui/Switch.svelte';
  import StatusDot from '$lib/components/ui/StatusDot.svelte';
  import { host } from '$lib/desktop/host.svelte.js';
  import { ui } from '$lib/ui.svelte.js';
  import { statusKey, statusTone } from '$lib/utils.js';

  /** `live` keeps to what is used while connected; the rest is under Devices. */
  let { device, live = false } = $props();

  const connected = $derived(device.status === 'connected');
  // Speech sits well below full scale, so the meter is stretched to show it.
  const level = $derived(Math.min(1, device.micLevel * 3));
  // Open for a connected phone, one line otherwise, until the user says.
  let chosen = $state(null);
  const open = $derived(chosen ?? connected);
  const change = (changes) => host.change(device.id, changes);
</script>

<Card class="card-list">
  <div class="row">
    <button class="row-main flex-1 text-start cursor-pointer" aria-expanded={open} onclick={() => (chosen = !open)}>
      <ChevronDown class="w-4 h-4 shrink-0 text-muted-foreground transition-transform duration-200 {open ? '' : '-rotate-90 rtl:rotate-90'}" />
      <IconTile icon={Smartphone} tone={statusTone(device.status)} size="lg" ring={connected} />
      <div class="text-stack">
        <div class="t-heading truncate">{device.name}</div>
        <div class="flex items-center gap-2 t-sub">
          <StatusDot tone={statusTone(device.status)} />
          <span>{$t(statusKey(device.status))}</span>
          <ShieldCheck class="w-3 h-3 text-success" />
          {#if connected}
            <LinkKind usb={device.overUsb} />
          {/if}
        </div>
      </div>
    </button>
    <div class="flex items-center gap-1 shrink-0">
      {#if device.status === 'online'}
        <Button size="sm" variant="secondary" disabled={host.asked[device.id]} onclick={() => host.connect(device.id)}>
          {host.asked[device.id] ? $t('devices.asked') : $t('common.connect')}
        </Button>
      {/if}
      {#if connected}
        <Button variant="ghost" size="icon" title={$t('common.disconnect')} aria-label={$t('common.disconnect')} onclick={() => host.disconnect(device.id)}>
          <Unplug class="w-4 h-4" />
        </Button>
      {/if}
      {#if !live}
        <Button
          variant="ghost"
          size="icon"
          title={$t('devices.forgetDevice')}
          aria-label={$t('devices.forgetNamed', { values: { name: device.name } })}
          class="text-muted-foreground hover:text-destructive"
          onclick={() => (ui.forget = { name: device.name, run: () => host.forget(device.id) })}
        >
          <Trash2 class="w-4 h-4" />
        </Button>
      {/if}
    </div>
  </div>

  {#if open}
  <div class="flex flex-col">
    <ChannelCard
      icon={Mic}
      offIcon={MicOff}
      tone="success"
      title={$t('live.mic')}
      from={device.name}
      to={$t('devices.thisPc')}
      enabled={device.allowMic}
      onToggle={(on) => change({ allowMic: on })}
      {connected}
      pct={level * 100}
      scale={device.allowMic ? level : 0}
    />
    {#if device.allowMic}
      <div class="px-4 pb-4">
        <GainSlider showLabel={false} label={$t('live.gain')} color="success" bind:value={() => device.micGain, (v) => change({ micGain: v })} />
      </div>
    {/if}
  </div>

  <div class="flex flex-col">
    <ChannelCard
      icon={Volume2}
      offIcon={VolumeX}
      tone="primary"
      title={$t('live.speaker')}
      from={$t('devices.thisPc')}
      to={device.name}
      enabled={device.allowSpeaker}
      onToggle={(on) => change({ allowSpeaker: on })}
      meter={false}
    />
    {#if device.allowSpeaker}
      <div class="px-4 pb-4">
        <GainSlider showLabel={false} label={$t('live.volume')} color="primary" bind:value={() => device.speakerGain, (v) => change({ speakerGain: v })} />
      </div>
    {/if}
  </div>

  {#if !live}
    <SettingRow title={$t('devices.allowMedia')} desc={$t('devices.allowMediaDesc')} toggle>
      <Switch checked={device.allowMedia} onCheckedChange={(on) => change({ allowMedia: on })} />
    </SettingRow>
    <SettingRow title={$t('devices.showPlaying')} desc={$t('devices.showPlayingDesc')} toggle>
      <Switch checked={device.showNowPlaying} onCheckedChange={(on) => change({ showNowPlaying: on })} />
    </SettingRow>
    <button class="row row-press" onclick={() => (ui.rename = { name: device.name, run: (name) => change({ name }) })}>
      <div class="text-stack">
        <div class="text-sm font-medium">{$t('devices.name')}</div>
        <div class="t-sub truncate">{device.name}</div>
      </div>
      <Pencil class="w-4 h-4 text-muted-foreground shrink-0" />
    </button>
  {/if}
  {/if}
</Card>
