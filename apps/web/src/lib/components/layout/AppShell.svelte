<script lang="ts">
  import type { Snippet } from 'svelte';
  import Messages from './Messages.svelte';

  // Vertical app layout: [header] / [scrolling content] / [footer] (+ [overlay]), with the app's
  // messages floating right above the footer.
  // Only the content area scrolls; header and footer stay put, so content is clipped at them
  // instead of sliding under the Android status/navigation bars. Safe-area padding lives in the
  // layout tokens, not in individual pages.
  //
  // RULE: nothing inside `children` may be position:fixed. Page transitions apply a transform to
  // the content wrapper, and a transformed ancestor re-anchors fixed descendants to itself.
  // Floating UI goes in `overlay`.
  let {
    header,
    footer,
    overlay,
    resetKey,
    desktop = false,
    rail = false,
    children,
  }: {
    header?: Snippet;
    footer?: Snippet;
    overlay?: Snippet;
    resetKey?: unknown;
    desktop?: boolean;
    rail?: boolean;
    children?: Snippet;
  } = $props();

  let scroller = $state<HTMLDivElement | undefined>();
  let scrolled = $state(false);

  // Start at the top whenever resetKey (the active tab) changes.
  $effect(() => {
    void resetKey;
    scroller?.scrollTo(0, 0);
  });
</script>

<div class={['app-frame text-foreground select-none', rail && 'has-rail', desktop && 'is-window']}>
  <div class={['app-top', scrolled && 'is-scrolled']}>
    <div class={['sonduit-shell flex flex-col gap-3', desktop && 'is-desktop']}>
      {@render header?.()}
    </div>
  </div>

  <div class="app-scroll" bind:this={scroller} onscroll={() => (scrolled = (scroller?.scrollTop ?? 0) > 2)}>
    <div class={['sonduit-shell', desktop && 'is-desktop']}>
      {@render children?.()}
    </div>
  </div>

  <Messages />
  {@render footer?.()}
  {@render overlay?.()}
</div>
