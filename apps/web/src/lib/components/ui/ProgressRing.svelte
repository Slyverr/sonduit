<script lang="ts">
  // How far something is, as the glowing rim of the round 40px button beside it in the markup. It
  // takes no room of its own. Look comes from `.rim` (see styles/components.css).
  // `lit`: it is moving, so it glows.
  let { value, lit = false } = $props();

  const done = $derived(Math.min(1, Math.max(0, value)));
</script>

<svg class="rim" data-lit={lit} viewBox="0 0 46 46" fill="none" stroke-width="3" aria-hidden="true">
  <circle cx="23" cy="23" r="21.5" class="rim-track" />
  {#if done > 0}
    <circle
      cx="23"
      cy="23"
      r="21.5"
      class="rim-done"
      pathLength="1"
      stroke-linecap="round"
      stroke-dasharray="{done} 1"
    />
  {/if}
</svg>
