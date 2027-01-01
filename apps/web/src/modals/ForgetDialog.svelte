<script lang="ts">
  import { t } from 'svelte-i18n';
  import Button from '$lib/components/ui/Button.svelte';
  import Dialog from '$lib/components/ui/Dialog.svelte';
  import { ui } from '$lib/ui.svelte.ts';

  function confirm() {
    ui.forget?.run();
    ui.forget = null;
  }
</script>

<Dialog
  bind:open={() => ui.forget !== null, (open) => !open && (ui.forget = null)}
  title={$t('devices.forgetTitle', { values: { name: ui.forget?.name ?? '' } })}
>
  <p class="t-sub leading-relaxed">{$t('devices.forgetBody')}</p>
  <div class="flex justify-end gap-2">
    <Button variant="secondary" onclick={() => (ui.forget = null)}>{$t('common.cancel')}</Button>
    <Button variant="destructive" onclick={confirm}>{$t('devices.forget')}</Button>
  </div>
</Dialog>
