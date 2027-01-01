<script lang="ts">
  // The app's messages, floating over the end of the page: nothing moves to make room for them.
  import { flip } from 'svelte/animate';
  import { fly } from 'svelte/transition';
  import { t } from 'svelte-i18n';
  import { AlertCircle, Info, X } from '@lucide/svelte';
  import Button from '$lib/components/ui/Button.svelte';
  import { messages, type AppMessage } from '$lib/messages.svelte.ts';
  import { dur, easing, DURATION } from '$lib/motion.ts';

  const BRIEF_MS = 6000;

  /** Closes a brief message once it has been there long enough to read. */
  function expire({ text, brief }: AppMessage) {
    return () => {
      const timer = brief ? setTimeout(() => messages.close(text), BRIEF_MS) : undefined;
      return () => clearTimeout(timer);
    };
  }
</script>

<div class="messages">
  <div class="message-list" role="status">
    {#each messages.shown as message (message.text)}
      <div
        class="message"
        data-tone={message.tone}
        {@attach expire(message)}
        animate:flip={{ duration: dur(DURATION.base), easing }}
        transition:fly={{ y: 24, duration: dur(DURATION.base), easing }}
      >
        <span class="message-icon">
          {#if message.tone === 'info'}<Info class="w-4 h-4" />{:else}<AlertCircle class="w-4 h-4" />{/if}
        </span>
        <span class="min-w-0 flex-1 break-words">{message.text}</span>
        <Button
          variant="ghost"
          size="icon"
          class="shrink-0"
          aria-label={$t('common.close')}
          onclick={() => messages.close(message.text)}
        >
          <X class="w-4 h-4" />
        </Button>
      </div>
    {/each}
  </div>
</div>
