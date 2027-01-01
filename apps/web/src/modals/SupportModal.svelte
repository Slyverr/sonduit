<script lang="ts">
  import { t } from 'svelte-i18n';
  import { Heart, Star } from '@lucide/svelte';
  import Dialog from '$lib/components/ui/Dialog.svelte';
  import { FUNDING_URL, REPOSITORY_URL } from '$lib/config.ts';
  import { providerName } from '$lib/providers.ts';
  import { ui } from '$lib/ui.svelte.ts';
</script>

<Dialog bind:open={ui.support} title={$t('modals.supportTitle')}>
  <p class="t-sub leading-relaxed">{$t('modals.supportDesc')}</p>

  <a href={FUNDING_URL} target="_blank" rel="noreferrer" class="btn-cta">
    <Heart class="w-4 h-4" />
    {$t('modals.fundBtn', { values: { name: providerName(FUNDING_URL) } })}
  </a>

  <a href={REPOSITORY_URL} target="_blank" rel="noreferrer" class="btn-cta" data-variant="outline">
    <Star class="w-4 h-4" />
    {$t('modals.githubBtn')}
  </a>
</Dialog>
