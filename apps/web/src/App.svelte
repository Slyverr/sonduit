<script>
  import { onMount } from 'svelte';
  import PhoneApp from './PhoneApp.svelte';
  import DesktopApp from './DesktopApp.svelte';
  import ForgetDialog from './modals/ForgetDialog.svelte';
  import SupportModal from './modals/SupportModal.svelte';
  import { setupI18n } from '$lib/i18n/index.js';
  import { initMotion } from '$lib/motion-choice.svelte.js';
  import { initTheme } from '$lib/theme.svelte.js';
  import * as shell from '$lib/shell.js';

  setupI18n();
  initTheme();
  initMotion();

  let platform = $state('');

  onMount(async () => {
    platform = await shell.platform();
  });
</script>

{#if platform === 'android'}
  <PhoneApp />
{:else if platform === 'desktop'}
  <DesktopApp />
{/if}
<SupportModal />
<ForgetDialog />
