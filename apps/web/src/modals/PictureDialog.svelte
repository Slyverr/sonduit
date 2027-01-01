<script lang="ts">
  import { t } from 'svelte-i18n';
  import { AlertCircle, Image } from '@lucide/svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import Dialog from '$lib/components/ui/Dialog.svelte';
  import IconTile from '$lib/components/ui/IconTile.svelte';
  import Notice from '$lib/components/ui/Notice.svelte';
  import { ICONS } from '$lib/desktop/pictures.ts';
  import { shrinkPicture } from '$lib/picture.ts';
  import { ui } from '$lib/ui.svelte.ts';

  let files = $state<HTMLInputElement | undefined>();
  let failed = $state(false);

  $effect(() => {
    if (ui.picture) failed = false;
  });

  function choose(picture: string) {
    ui.picture?.run(picture);
    ui.picture = null;
  }

  async function read(event: Event & { currentTarget: HTMLInputElement }) {
    const file = event.currentTarget.files?.[0];
    // The same file can then be chosen again.
    event.currentTarget.value = '';
    if (!file) return;
    const asked = ui.picture;
    const picture = await shrinkPicture(file).catch(() => '');
    // Closed, or opened for another device, while it was read.
    if (ui.picture !== asked) return;
    if (picture) choose(picture);
    else failed = true;
  }
</script>

<Dialog
  bind:open={() => ui.picture !== null, (open) => !open && (ui.picture = null)}
  title={$t('devices.pictureTitle')}
>
  <div class="grid grid-cols-4 gap-2">
    {#each ICONS as choice (choice.picture)}
      {const chosen = $derived(ui.picture?.picture === choice.picture)}
      <button
        class="flex justify-center p-2 rounded-xl cursor-pointer transition hover:bg-muted active:bg-muted"
        title={$t(choice.label)}
        aria-label={$t(choice.label)}
        aria-pressed={chosen}
        onclick={() => choose(choice.picture)}
      >
        <IconTile icon={choice.icon} tone={chosen ? 'primary' : 'muted'} size="lg" />
      </button>
    {/each}
  </div>
  {#if failed}
    <Notice tone="danger" icon={AlertCircle}>{$t('devices.pictureHint')}</Notice>
  {/if}
  <input bind:this={files} type="file" accept="image/*" class="hidden" onchange={read} />
  <Button variant="secondary" class="w-full" onclick={() => files?.click()}>
    <Image class="w-4 h-4" />
    {$t('devices.choosePhoto')}
  </Button>
</Dialog>
