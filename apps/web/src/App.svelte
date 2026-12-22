<script>
  import { onMount } from 'svelte';
  import PairForm from './PairForm.svelte';
  import Link from './Link.svelte';
  import * as shell from './shell.js';

  // undefined while loading, null when not paired, otherwise the computer's name.
  let host = $state();
  let error = $state('');

  onMount(async () => {
    try {
      host = await shell.paired();
    } catch (e) {
      host = null;
      error = String(e);
    }
  });
</script>

<main>
  <h1>Sonduit</h1>
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
  {#if host === null}
    <PairForm onpaired={(name) => ((host = name), (error = ''))} />
  {:else if host}
    <Link {host} onforgot={() => (host = null)} />
  {/if}
</main>
