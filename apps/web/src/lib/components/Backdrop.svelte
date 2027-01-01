<script lang="ts">
  // What lies behind the whole app. Look comes from styles/glass.css.
  import { backdrop } from '$lib/backdrop.svelte.ts';

  const photo = $derived(backdrop.choice === 'photo' ? backdrop.photo : null);
</script>

{#if backdrop.choice !== 'none'}
  <div class="backdrop" data-scene={backdrop.choice} style:--light={photo?.light} aria-hidden="true">
    {#if photo}
      <img src={photo.image} alt="" class="w-full h-full object-cover" />
    {/if}
  </div>
{/if}
