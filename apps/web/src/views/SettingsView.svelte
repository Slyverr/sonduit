<script>
  import { onMount } from 'svelte';
  import { t, locale } from 'svelte-i18n';
  import { Sun, Moon, SunMoon } from 'lucide-svelte';
  import BackdropPicker from '$lib/components/BackdropPicker.svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import SegmentedControl from '$lib/components/ui/SegmentedControl.svelte';
  import SettingRow from '$lib/components/ui/SettingRow.svelte';
  import Switch from '$lib/components/ui/Switch.svelte';
  import * as shell from '$lib/shell.js';
  import Button from '$lib/components/ui/Button.svelte';
  import { findUpdate } from '$lib/update.js';
  import { LOCALES, setLanguage } from '$lib/i18n/index.js';
  import { motion, setMotion } from '$lib/motion-choice.svelte.js';
  import { theme, setTheme } from '$lib/theme.svelte.js';
  import { APP_VERSION } from '$lib/config.js';
  import logo from '../assets/sonduit-logo.svg';

  /** `children`: the settings only one of the two apps has. */
  let { desktop = false, children } = $props();

  /** `null` where windows cannot stay on top, so there is no switch. */
  let onTop = $state(null);
  let atLogin = $state(false);
  onMount(async () => {
    // The tray menu can change it too, so it is read each time the screen opens.
    if (!desktop) return;
    onTop = await shell.alwaysOnTop();
    atLogin = await shell.startAtLogin();
  });

  function keepOnTop(value) {
    onTop = value;
    shell.setAlwaysOnTop(value);
  }

  async function startAtLogin(value) {
    atLogin = value;
    // Shown as it is, not as asked, when it cannot be written.
    await shell.setStartAtLogin(value).catch(async () => (atLogin = await shell.startAtLogin()));
  }

  // 'idle', 'checking', 'latest', 'failed', or the newer release.
  let update = $state('idle');

  async function checkUpdate() {
    update = 'checking';
    update = await findUpdate(APP_VERSION).then(
      (found) => found ?? 'latest',
      () => 'failed'
    );
  }

  const themes = $derived([
    { id: 'auto', label: $t('settings.auto'), icon: SunMoon },
    { id: 'dark', label: $t('settings.dark'), icon: Moon },
    { id: 'light', label: $t('settings.light'), icon: Sun },
  ]);
  const motions = $derived([
    { id: 'auto', label: $t('settings.auto') },
    { id: 'full', label: $t('settings.motionFull') },
    { id: 'reduced', label: $t('settings.motionReduced') },
  ]);
</script>

<div class="stack">
  <Card class="card-pad">
    <div class="flex flex-col gap-2">
      <span class="t-label">{$t('settings.appearance')}</span>
      <SegmentedControl options={themes} value={theme.choice} onchange={setTheme} />
    </div>

    <div class="flex flex-col gap-2">
      <span class="t-label">{$t('settings.motion')}</span>
      <SegmentedControl options={motions} value={motion.choice} onchange={setMotion} />
    </div>

    <div class="flex flex-col gap-2">
      <span class="t-label">{$t('settings.background')}</span>
      <BackdropPicker />
    </div>

    <div class="flex flex-col gap-2">
      <span class="t-label">{$t('settings.language')}</span>
      <div class="grid grid-cols-2 gap-2">
        {#each LOCALES as lang (lang.code)}
          <button class="chip" data-size="lg" data-on={$locale?.startsWith(lang.code)} onclick={() => setLanguage(lang.code)}>
            {lang.label}
          </button>
        {/each}
      </div>
    </div>
  </Card>

  <div class="stack-column">
    {#if desktop}
      <Card class="card-list">
        <SettingRow title={$t('settings.autostart')} desc={$t('settings.autostartDesc')} toggle>
          <Switch checked={atLogin} onCheckedChange={startAtLogin} />
        </SettingRow>
        {#if onTop !== null}
          <SettingRow title={$t('settings.onTop')} desc={$t('settings.onTopDesc')} toggle>
            <Switch checked={onTop} onCheckedChange={keepOnTop} />
          </SettingRow>
        {/if}
      </Card>
    {/if}

    {@render children?.()}

    <Card class="card-list">
      <div class="row-main p-4">
        <img src={logo} alt="" class="w-10 h-10 shrink-0" />
        <div class="text-stack flex-1">
          <div class="t-title">{$t('app.name')}</div>
          <div class="t-sub t-mono">v{APP_VERSION}</div>
        </div>
        {#if typeof update === 'object'}
          <a class="pill shrink-0" href={update.url}>{$t('settings.newVersion', { values: { v: update.version } })}</a>
        {:else}
          <Button size="sm" variant="secondary" class="shrink-0" onclick={checkUpdate} disabled={update === 'checking'}>
            {update === 'latest' ? $t('settings.upToDate') : update === 'failed' ? $t('settings.checkFailed') : $t('settings.checkUpdate')}
          </Button>
        {/if}
      </div>
    </Card>
  </div>
</div>
