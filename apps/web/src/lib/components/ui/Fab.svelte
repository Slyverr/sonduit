<script lang="ts">
  import { cn } from '$lib/utils.ts';

  // Floating action button. Position/size come from the layout tokens (styles/layout.css).
  let { class: className = '', children, ...rest } = $props();
</script>

<div class="fab-anchor">
  <div class="sonduit-shell fab-row">
    <button
      class={cn(
        'fab rounded-2xl bg-primary text-primary-foreground shadow-lg shadow-primary/30 flex items-center justify-center cursor-pointer transition active:scale-95 hover:brightness-105',
        className
      )}
      {...rest}
    >
      {@render children?.()}
    </button>
  </div>
</div>
