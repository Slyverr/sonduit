<script>
  // How far something is, as a ring around a round button. It lies outside the button and takes no
  // room of its own.
  let { value } = $props();
</script>

<svg class="absolute -inset-1 -rotate-90 pointer-events-none" viewBox="0 0 48 48" fill="none" stroke-width="2" aria-hidden="true">
  <circle cx="24" cy="24" r="23" class="stroke-border" />
  <circle cx="24" cy="24" r="23" class="stroke-foreground" pathLength="1" stroke-dasharray="{value} 1" />
</svg>
