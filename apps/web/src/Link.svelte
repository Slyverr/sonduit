<script>
  import { onMount } from 'svelte';
  import * as shell from './shell.js';

  let { host, onforgot } = $props();

  let link = $state({ running: false, linked: false, dismissed: false, roundTripMs: 0 });
  let microphone = $state(true);
  let speaker = $state(true);
  let error = $state('');

  let summary = $derived(
    !link.running
      ? link.dismissed
        ? 'Disconnected by the computer'
        : 'Not connected'
      : link.linked
        ? `Connected · ${link.roundTripMs.toFixed(0)} ms`
        : 'Looking for the computer…'
  );

  async function run(action) {
    error = '';
    try {
      await action();
      link = await shell.status();
    } catch (e) {
      error = String(e);
    }
  }

  onMount(() => {
    run(() => shell.setAudio(microphone, speaker));
    const poll = setInterval(async () => {
      try {
        link = await shell.status();
      } catch (e) {
        error = String(e);
      }
    }, 500);
    return () => clearInterval(poll);
  });

  const toggle = () => run(link.running ? shell.disconnect : shell.connect);
  const apply = () => run(() => shell.setAudio(microphone, speaker));

  async function forget() {
    await run(shell.forget);
    if (!error) onforgot();
  }
</script>

<section>
  <h2>{host}</h2>
  <p aria-live="polite">{summary}</p>
  <button class="primary" onclick={toggle}>{link.running ? 'Disconnect' : 'Connect'}</button>

  <label class="switch">
    Microphone
    <input type="checkbox" role="switch" bind:checked={microphone} onchange={apply} />
  </label>
  <label class="switch">
    Speaker
    <input type="checkbox" role="switch" bind:checked={speaker} onchange={apply} />
  </label>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
  <button onclick={forget}>Forget this computer</button>
</section>
