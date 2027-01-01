<script lang="ts">
  import { fly } from 'svelte/transition';
  import { dur, easing, DURATION } from '$lib/motion.ts';

  // The tab's content, sliding in when the tab changes.
  let { key, children } = $props();
</script>

{#key key}
  <div in:fly={{ y: 10, duration: dur(DURATION.base), easing }}>
    {@render children?.()}
  </div>
{/key}
