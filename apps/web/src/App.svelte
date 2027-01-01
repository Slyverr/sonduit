<script lang="ts">
  import { onMount } from 'svelte';
  import PhoneApp from './PhoneApp.svelte';
  import DesktopApp from './DesktopApp.svelte';
  import ForgetDialog from './modals/ForgetDialog.svelte';
  import SupportModal from './modals/SupportModal.svelte';
  import Backdrop from '$lib/components/Backdrop.svelte';
  import { initBackdrop } from '$lib/backdrop.svelte.ts';
  import { setupI18n } from '$lib/i18n/index.ts';
  import { initMotion } from '$lib/motion-choice.svelte.ts';
  import { initTheme } from '$lib/theme.svelte.ts';
  import * as shell from '$lib/shell.ts';

  setupI18n();
  initTheme();
  initMotion();
  initBackdrop();

  let platform = $state('');

  onMount(async () => {
    platform = await shell.platform();
  });
</script>

<Backdrop />
{#if platform === 'android'}
  <PhoneApp />
{:else if platform === 'desktop'}
  <DesktopApp />
{/if}
<SupportModal />
<ForgetDialog />
