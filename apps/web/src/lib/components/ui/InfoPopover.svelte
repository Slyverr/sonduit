<script lang="ts">
  // A small icon button that opens a short explanation next to it. Use for "what does this mean?" hints
  // that do not deserve a line of permanent text. The trigger is a real button (keyboard + screen reader).
  import { Popover } from 'bits-ui';

  let { label, title = '', body = '', children, class: className = '' } = $props();
</script>

<Popover.Root>
  <Popover.Trigger
    aria-label={label}
    class="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full cursor-pointer transition hover:bg-muted active:bg-muted {className}"
  >
    {@render children?.()}
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content
      sideOffset={8}
      collisionPadding={16}
      class="anim-pop z-50 flex w-64 max-w-[calc(100vw-2rem)] flex-col gap-1 rounded-xl border border-border bg-card p-3 text-card-foreground shadow-xl focus:outline-none"
    >
      {#if title}<div class="text-sm font-semibold">{title}</div>{/if}
      <p class="t-sub leading-relaxed">{body}</p>
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
