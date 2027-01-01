<script lang="ts">
  import { t } from 'svelte-i18n';
  import { Dialog } from 'bits-ui';
  import { X } from '@lucide/svelte';

  let { open = $bindable(false), title = '', children } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay class="anim-overlay fixed inset-0 z-50 bg-black/55 backdrop-blur-[2px]" />
    <Dialog.Content
      class="sheet anim-sheet fixed bottom-0 left-1/2 z-50 flex w-full max-w-[480px] -translate-x-1/2 flex-col gap-4 max-h-[88dvh] overflow-y-auto rounded-t-3xl border border-b-0 border-border bg-card p-4 pb-[max(1rem,env(safe-area-inset-bottom))] text-card-foreground shadow-2xl focus:outline-none"
    >
      <div class="sheet-grip h-1 w-10 shrink-0 self-center rounded-full bg-border"></div>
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
