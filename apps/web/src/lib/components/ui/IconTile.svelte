<script>
  // Rounded icon tile. Look comes from `.tile` (see styles/components.css).
  let { icon: Icon, tone = 'muted', size = 'md', ring = false, class: className = '', children } = $props();
  const iconSize = $derived(size === 'lg' ? 'w-5 h-5' : 'w-4 h-4');
</script>

<div class="tile {className}" data-tone={tone} data-size={size} data-ring={ring}>
  {#if children}
    {@render children()}
  {:else if Icon}
    <Icon class={iconSize} />
  {/if}
</div>
