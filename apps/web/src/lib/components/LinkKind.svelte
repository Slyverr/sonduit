<script lang="ts">
  import { t } from 'svelte-i18n';
  import { Usb, Wifi } from '@lucide/svelte';

  /** `usb` is null or absent while the way to the other side is not known. `compact` shows the icon alone. */
  let { usb, compact = false } = $props();

  const Icon = $derived(usb ? Usb : Wifi);
  const name = $derived(usb ? $t('common.usb') : $t('common.wifi'));
</script>

{#if usb != null}
  <span class="flex items-center gap-1 shrink-0 text-muted-foreground" title={compact ? name : undefined}>
    <Icon class="w-3.5 h-3.5" aria-hidden="true" />
    <span class={compact ? 'sr-only' : ''}>{name}</span>
  </span>
{/if}
