<script>
  // Inline status message (info / warning / danger). Slides in and out so state changes feel alive.
  import { slide } from 'svelte/transition';
  import { cn } from '$lib/utils.js';
  import { dur, easing, DURATION } from '$lib/motion.js';

  let { tone = 'warning', icon: Icon = null, class: className = '', children } = $props();
</script>

<div
  class={cn('notice flex items-start gap-2', className)}
  data-tone={tone}
  role="status"
  transition:slide={{ duration: dur(DURATION.base), easing }}
>
  {#if Icon}<span class="flex h-5 shrink-0 items-center"><Icon class="w-4 h-4" /></span>{/if}
  <span class="min-w-0">{@render children?.()}</span>
</div>
