<script lang="ts">
  // The choices of what lies behind the app, each a small sight of itself.
  import type { Snippet } from 'svelte';
  import { t } from 'svelte-i18n';
  import { AlertCircle, Ban, Image, Pencil } from '@lucide/svelte';
  import Notice from '$lib/components/ui/Notice.svelte';
  import { SCENES, backdrop, setBackdrop, setPhoto, type BackdropChoice, type Scene } from '$lib/backdrop.svelte.ts';
  import { shrinkBackdrop } from '$lib/picture.ts';

  let files = $state<HTMLInputElement | undefined>();
  let error = $state('');

  function choose(choice: BackdropChoice) {
    error = '';
    setBackdrop(choice);
  }

  /** Back to the photo there is; pressed again, or without one, another is picked. */
  function choosePhoto() {
    if (backdrop.photo && backdrop.choice !== 'photo') choose('photo');
    else files?.click();
  }

  async function read(event: Event & { currentTarget: HTMLInputElement }) {
    const file = event.currentTarget.files?.[0];
    // The same file can then be chosen again.
    event.currentTarget.value = '';
    if (!file) return;
    let next;
    try {
      next = await shrinkBackdrop(file);
    } catch {
      error = 'devices.pictureHint';
      return;
    }
    try {
      setPhoto(next);
      error = '';
    } catch {
      error = 'settings.photoFullHint';
    }
  }

  const names = $derived<Record<Scene, string>>({
    aurora: $t('settings.sceneAurora'),
    dusk: $t('settings.sceneDusk'),
    ember: $t('settings.sceneEmber'),
  });
</script>

{#snippet swatch(id: BackdropChoice, name: string, run: () => void, content?: Snippet)}
  <button
    class="swatch"
    data-scene={id}
    data-on={backdrop.choice === id}
    title={name}
    aria-label={name}
    aria-pressed={backdrop.choice === id}
    onclick={run}
  >
    {@render content?.()}
  </button>
{/snippet}

{#snippet none()}<Ban class="w-4 h-4" />{/snippet}
{#snippet photo()}
  {#if backdrop.photo}
    <img src={backdrop.photo.image} alt="" class="w-full h-full object-cover" />
    {#if backdrop.choice === 'photo'}
      <span class="swatch-edit" aria-hidden="true">
        <Pencil class="w-3.5 h-3.5" />
      </span>
    {/if}
  {:else}
    <Image class="w-4 h-4" />
  {/if}
{/snippet}

<div class="grid grid-cols-5 gap-2">
  {@render swatch('none', $t('settings.sceneNone'), () => choose('none'), none)}
  {#each SCENES as scene (scene)}
    {@render swatch(scene, names[scene], () => choose(scene))}
  {/each}
  {@render swatch('photo', $t('devices.choosePhoto'), choosePhoto, photo)}
</div>
{#if error}
  <Notice tone="danger" icon={AlertCircle}>{$t(error)}</Notice>
{/if}
<input bind:this={files} type="file" accept="image/*" class="hidden" onchange={read} />
