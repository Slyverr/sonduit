<script lang="ts">
  import { t } from 'svelte-i18n';
  import Card from '$lib/components/ui/Card.svelte';
  import ConnectionDetails from '$lib/components/ConnectionDetails.svelte';
  import SegmentedControl from '$lib/components/ui/SegmentedControl.svelte';
  import SettingRow from '$lib/components/ui/SettingRow.svelte';
  import Switch from '$lib/components/ui/Switch.svelte';
  import { link } from '$lib/phone/link.svelte.ts';
  import type { HeadphonesGoneChoice } from '$lib/audio-policy.ts';
  import type { AudioProfile } from '$lib/shell.ts';

  const profiles = $derived([
    { id: 'auto', label: $t('tuning.auto'), sub: $t('tuning.balanced') },
    { id: 'low', label: $t('tuning.low'), sub: $t('tuning.fastest') },
    { id: 'stable', label: $t('tuning.stable'), sub: $t('tuning.smoothest') },
  ]);
  const whenGone = $derived([
    { id: 'pause', label: $t('tuning.gonePause') },
    { id: 'mute', label: $t('tuning.goneMute') },
    { id: 'keep', label: $t('tuning.goneKeep') },
  ]);
  const figures = $derived(link.status.link);
  const live = $derived(
    figures &&
      $t('tuning.live', {
        values: { live: Math.round(figures.bufferMs ?? 0), target: Math.round(figures.targetMs ?? 0) },
      })
  );

  function choose(profile: AudioProfile) {
    link.prefs.profile = profile;
    link.tune();
  }

  function chooseGone(choice: HeadphonesGoneChoice) {
    link.prefs.headphonesGone = choice;
    link.apply();
  }
</script>

<div class="stack">
  <Card class="card-pad">
    <div class="flex flex-col gap-2">
      <div class="flex items-center justify-between gap-3">
        <span class="t-label">{$t('tuning.title')}</span>
        {#if live}
          <span class="t-mono text-xs text-muted-foreground" dir="ltr">{live}</span>
        {/if}
      </div>
      <SegmentedControl options={profiles} value={link.prefs.profile} onchange={choose} />
    </div>

    <div class="flex flex-col gap-2">
      <span class="t-label">{$t('tuning.gone')}</span>
      <SegmentedControl options={whenGone} value={link.prefs.headphonesGone} onchange={chooseGone} />
    </div>
  </Card>

  <Card class="card-list">
    <SettingRow toggle title={$t('tuning.smart')} desc={$t('tuning.smartDesc')}>
      <Switch bind:checked={link.prefs.smartAudio} onCheckedChange={() => link.apply()} />
    </SettingRow>
    <SettingRow toggle title={$t('tuning.aec')} desc={$t('tuning.aecDesc')}>
      <Switch bind:checked={link.prefs.echoCancel} onCheckedChange={() => link.apply()} />
    </SettingRow>
  </Card>

  {#if figures}
    <ConnectionDetails link={figures} />
  {/if}
</div>
