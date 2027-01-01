<script lang="ts">
  import { t } from 'svelte-i18n';
  import Button from '$lib/components/ui/Button.svelte';
  import Dialog from '$lib/components/ui/Dialog.svelte';
  import { ui } from '$lib/ui.svelte.ts';

  let name = $state('');

  $effect(() => {
    if (ui.rename) name = ui.rename.name;
  });

  function save(event: SubmitEvent) {
    event.preventDefault();
    ui.rename?.run(name.trim());
    ui.rename = null;
  }
</script>

<Dialog bind:open={() => ui.rename !== null, (open) => !open && (ui.rename = null)} title={$t('devices.renameTitle')}>
  <form class="flex flex-col gap-4" onsubmit={save}>
    <input bind:value={name} type="text" maxlength="40" required aria-label={$t('devices.name')} class="field" />
    <div class="flex justify-end gap-2">
      <Button type="button" variant="secondary" onclick={() => (ui.rename = null)}>{$t('common.cancel')}</Button>
      <Button type="submit" disabled={!name.trim()}>{$t('common.save')}</Button>
    </div>
  </form>
</Dialog>
