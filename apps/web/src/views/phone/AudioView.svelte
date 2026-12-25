<script>
  import { t } from 'svelte-i18n';
  import Card from '$lib/components/ui/Card.svelte';
  import ConnectionDetails from '$lib/components/ConnectionDetails.svelte';
  import SegmentedControl from '$lib/components/ui/SegmentedControl.svelte';
  import SettingRow from '$lib/components/ui/SettingRow.svelte';
  import Switch from '$lib/components/ui/Switch.svelte';
  import { link } from '$lib/phone/link.svelte.js';

  const profiles = $derived([
    { id: 'auto', label: $t('tuning.auto'), sub: $t('tuning.balanced') },
    { id: 'low', label: $t('tuning.low'), sub: $t('tuning.fastest') },
    { id: 'stable', label: $t('tuning.stable'), sub: $t('tuning.smoothest') },
  ]);
  const figures = $derived(link.status.link);
  const live = $derived(
    figures && $t('tuning.live', { values: { live: Math.round(figures.bufferMs), target: Math.round(figures.targetMs) } })
  );

  function choose(profile) {
    link.prefs.profile = profile;
    link.tune();
    // Whether the echo canceller runs depends on the profile.
    link.apply();
  }
</script>

<div class="stack">
  <Card class="card-pad">
    <div class="flex items-center justify-between gap-3">
      <div class="t-title">{$t('tuning.title')}</div>
      {#if live}
        <span class="t-mono text-xs text-muted-foreground" dir="ltr">{live}</span>
      {/if}
    </div>
    <SegmentedControl options={profiles} value={link.prefs.profile} onchange={choose} />
  </Card>

  <Card class="card-list">
    <SettingRow toggle title={$t('tuning.smart')} desc={$t('tuning.smartDesc')}>
      <Switch bind:checked={link.prefs.smartAudio} onCheckedChange={() => link.apply()} />
    </SettingRow>
    <SettingRow toggle title={$t('tuning.aec')} desc={$t('tuning.aecDesc')}>
      <Switch bind:checked={link.prefs.echoCancel} onCheckedChange={() => link.apply()} />
    </SettingRow>
    <SettingRow toggle title={$t('tuning.exclusive')} desc={$t('tuning.exclusiveDesc')}>
      <Switch bind:checked={link.prefs.exclusive} onCheckedChange={() => link.tune()} />
    </SettingRow>
  </Card>

  {#if figures}
    <ConnectionDetails link={figures} />
  {/if}
</div>
