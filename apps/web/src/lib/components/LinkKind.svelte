<script>
  import { t } from 'svelte-i18n';
  import { Usb, Wifi } from 'lucide-svelte';

  /** `usb` is null or absent while the way to the other side is not known. */
  let { usb } = $props();

  const Icon = $derived(usb ? Usb : Wifi);
</script>

{#if usb != null}
  <span class="flex items-center gap-1 shrink-0">
    <Icon class="w-3.5 h-3.5" aria-hidden="true" />
    {usb ? $t('common.usb') : $t('common.wifi')}
  </span>
{/if}
