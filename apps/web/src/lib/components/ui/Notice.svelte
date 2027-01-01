<script lang="ts">
  // Inline status message (info / warning / danger). Slides in and out so state changes feel alive.
  import { cn } from '$lib/utils.ts';
  import { reveal } from '$lib/motion.ts';

  let { tone = 'warning', icon: Icon = null, class: className = '', children } = $props();
</script>

<div class={cn('notice flex items-start gap-2', className)} data-tone={tone} role="status" transition:reveal>
  {#if Icon}
    <span class="flex h-5 shrink-0 items-center"><Icon class="w-4 h-4" /></span>
  {/if}
  <span class="min-w-0">{@render children?.()}</span>
</div>
