<script lang="ts">
  import { t } from 'svelte-i18n';
  import { Dialog } from 'bits-ui';
  import { X } from '@lucide/svelte';

  let { open = $bindable(false), title = '', children } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay class="anim-overlay fixed inset-0 z-50 bg-black/70 backdrop-blur-sm" />
    <Dialog.Content
      class="anim-dialog fixed left-1/2 top-1/2 z-50 w-[calc(100%-2rem)] max-w-sm -translate-x-1/2 -translate-y-1/2 flex flex-col gap-3 rounded-2xl border border-border bg-card p-4 text-card-foreground shadow-2xl focus:outline-none"
    >
      <div class="flex items-center justify-between">
        <Dialog.Title class="text-base font-bold tracking-tight">{title}</Dialog.Title>
        <Dialog.Close
          aria-label={$t('common.close')}
          class="inline-flex h-8 w-8 items-center justify-center rounded-full text-muted-foreground hover:bg-muted hover:text-foreground cursor-pointer transition"
        >
          <X class="h-4 w-4" />
        </Dialog.Close>
      </div>
      <div class="flex flex-col gap-4">
        {@render children?.()}
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
