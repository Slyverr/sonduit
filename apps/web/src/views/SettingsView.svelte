<script>
  import { t, locale } from 'svelte-i18n';
  import { Sun, Moon } from 'lucide-svelte';
  import Card from '$lib/components/ui/Card.svelte';
  import SegmentedControl from '$lib/components/ui/SegmentedControl.svelte';
  import { LOCALES, setLanguage } from '$lib/i18n/index.js';
  import { theme, setTheme } from '$lib/theme.svelte.js';
  import { APP_VERSION } from '$lib/config.js';
  import logo from '../assets/sonduit-logo.svg';

  const themes = $derived([
    { id: 'dark', label: $t('settings.dark'), icon: Moon },
    { id: 'light', label: $t('settings.light'), icon: Sun },
  ]);
</script>

<div class="stack">
  <Card class="card-pad">
    <div class="flex flex-col gap-2">
      <span class="t-label">{$t('settings.appearance')}</span>
      <SegmentedControl options={themes} value={theme.current} onchange={setTheme} />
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

  <Card class="card-list">
    <div class="row-main p-4">
      <img src={logo} alt="" class="w-10 h-10 shrink-0" />
      <div class="text-stack flex-1">
        <div class="t-title">{$t('app.name')}</div>
        <div class="t-sub t-mono">v{APP_VERSION}</div>
      </div>
    </div>
  </Card>
</div>
