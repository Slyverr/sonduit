<script lang="ts">
  // What is playing on the computer, with its buttons. `inline`: the card placed inside a page
  // (phone held sideways) instead of docked above the tabs.
  import { t } from 'svelte-i18n';
  import { slide } from 'svelte/transition';
  import { Music2, Pause, Play, SkipBack, SkipForward } from '@lucide/svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import IconTile from '$lib/components/ui/IconTile.svelte';
  import ProgressRing from '$lib/components/ui/ProgressRing.svelte';
  import { dur, easing, DURATION } from '$lib/motion.ts';
  import type { MediaAction, MediaState } from '$lib/shell.ts';

  let {
    media,
    onAction,
    inline = false,
  }: { media: MediaState; onAction: (action: MediaAction) => unknown; inline?: boolean } = $props();

  const track = $derived(media.track);
  const playing = $derived(Boolean(track?.playing));
  const title = $derived(!media.canSee ? $t('dock.controls') : track?.title || track?.player || $t('dock.title'));
  const subtitle = $derived(
    !media.canControl ? $t('dock.off') : !media.canSee ? '' : track ? track.artist || track.player : $t('dock.nothing')
  );
  // A new cover gets a fresh chance to load.
  let failed = $state('');
  const art = $derived(track?.art && track.art !== failed ? track.art : '');
</script>

{#snippet card()}
  <div class="dock-card">
    {#if art}
      <div class="tile overflow-hidden" data-size="lg">
        <img src={art} alt="" class="w-full h-full object-cover" onerror={() => (failed = art)} />
      </div>
    {:else}
      <IconTile tone={playing ? 'primary' : 'muted'} size="lg">
        <Music2 class="w-4 h-4" />
      </IconTile>
    {/if}

    <div class="min-w-0 flex-1">
      {#key title + subtitle}
        <!-- A title is in its own language, whatever the app's: cut at its own end, placed at ours. -->
        <div class="np-text flex flex-col items-start">
          <div class="t-title truncate max-w-full" dir="auto">{title}</div>
          {#if subtitle}
            <div class="t-sub truncate max-w-full" dir="auto">{subtitle}</div>
          {/if}
        </div>
      {/key}
    </div>

    <div class="flex items-center gap-2 shrink-0" dir="ltr">
      <Button
        variant="ghost"
        class="h-9 w-9 p-0"
        disabled={!media.canControl}
        aria-label={$t('dock.previous')}
        onclick={() => onAction('previous')}
      >
        <SkipBack class="w-4 h-4" />
      </Button>
      <div class="relative shrink-0">
        <Button
          class="h-10 w-10 p-0 rounded-full"
          disabled={!media.canControl}
          aria-label={playing ? $t('dock.pause') : $t('dock.play')}
          onclick={() => onAction('playpause')}
        >
          {#key playing}
            <span class="icon-pop">
              {#if !media.canSee}
                <!-- Play state is private: one neutral play/pause mark. -->
                <Play class="w-3 h-3 fill-current" />
                <Pause class="w-3 h-3 fill-current" />
              {:else if playing}
                <Pause class="w-4 h-4 fill-current" />
              {:else}
                <Play class="w-4 h-4 fill-current" />
              {/if}
            </span>
          {/key}
        </Button>
        {#if track?.length}
          <ProgressRing value={(track.position ?? 0) / track.length} lit={playing} />
        {/if}
      </div>
      <Button
        variant="ghost"
        class="h-9 w-9 p-0"
        disabled={!media.canControl}
        aria-label={$t('dock.next')}
        onclick={() => onAction('next')}
      >
        <SkipForward class="w-4 h-4" />
      </Button>
    </div>
  </div>
{/snippet}

{#if inline}
  <div class="media-inline">{@render card()}</div>
{:else}
  <div
    class="app-dock shrink-0 flex justify-center px-[var(--page-x)] py-2 bg-background"
    transition:slide|global={{ duration: dur(DURATION.base), easing }}
  >
    <div class="sonduit-shell">
      {@render card()}
    </div>
  </div>
{/if}
