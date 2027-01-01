<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { LucideIcon } from '@lucide/svelte';
  // Rounded icon tile. Look comes from `.tile` (see styles/components.css).
  // `picture`, an image's address, takes the icon's place.
  let {
    icon: Icon,
    picture = '',
    tone = 'muted',
    size = 'md',
    ring = false,
    class: className = '',
    children,
  }: {
    icon?: LucideIcon;
    picture?: string;
    tone?: string;
    size?: string;
    ring?: boolean;
    class?: string;
    children?: Snippet;
  } = $props();
  const iconSize = $derived(size === 'lg' ? 'w-5 h-5' : 'w-4 h-4');
</script>

<div class="tile {className}" data-tone={tone} data-size={size} data-ring={ring}>
  {#if picture}
    <img src={picture} alt="" class="w-full h-full object-cover" />
  {:else if children}
    {@render children()}
  {:else if Icon}
    <Icon class={iconSize} />
  {/if}
</div>
