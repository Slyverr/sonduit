<script lang="ts">
  // The computer asks this phone to connect. On every tab: the user may be anywhere in the app.
  import { t } from 'svelte-i18n';
  import Button from '$lib/components/ui/Button.svelte';
  import Dialog from '$lib/components/ui/Dialog.svelte';
  import { link } from '$lib/phone/link.svelte.ts';
</script>

<Dialog bind:open={link.asked} title={$t('live.askTitle', { values: { host: link.host ?? '' } })}>
  <p class="t-sub leading-relaxed">{$t('live.askBody')}</p>
  <div class="flex justify-end gap-2">
    <Button variant="secondary" onclick={() => (link.asked = false)}>{$t('live.notNow')}</Button>
    <Button onclick={() => link.connect()}>{$t('common.connect')}</Button>
  </div>
</Dialog>
