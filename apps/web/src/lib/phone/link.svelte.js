// The paired computer and the link to it.
import { poll } from '../poll.js';
import * as shell from '../shell.js';
import { loadPrefs, savePrefs } from './prefs.js';
import { connectionState } from './view.js';

const IDLE = {
  running: false,
  linked: false,
  dismissed: false,
  roundTripMs: 0,
  microphoneLevel: 0,
  speakerLevel: 0,
  media: null,
};

class PhoneLink {
  /** The computer's name; null when not paired, undefined until known. */
  host = $state();
  status = $state(IDLE);
  prefs = $state(loadPrefs(localStorage));
  error = $state('');
  opening = $state(false);
  state = $derived(connectionState(this.status, this.opening));

  /** Returns the function that stops watching the link. */
  start() {
    this.#run(async () => {
      this.host = await shell.paired();
    });
    this.apply();
    // Fast enough for the meters while there is something to meter; status() also reopens audio
    // devices Android has taken away, so it keeps running, slowly, the rest of the time.
    return poll(
      () => this.#refresh(),
      () => (this.status.running && document.visibilityState === 'visible' ? 80 : 1000)
    );
  }

  /** Saves the channel switches and volumes and hands them to the audio engine. */
  apply() {
    savePrefs(localStorage, this.prefs);
    const { micEnabled, spkEnabled, micGain, spkGain } = this.prefs;
    return this.#run(() => shell.setAudio(micEnabled, spkEnabled, micGain, spkGain));
  }

  async connect() {
    this.error = '';
    this.opening = true;
    await this.#run(shell.connect);
    await this.#refresh();
    this.opening = false;
  }

  async disconnect() {
    this.error = '';
    await this.#run(shell.disconnect);
    await this.#refresh();
  }

  async pressMedia(action) {
    await this.#run(() => shell.media(action));
  }

  async forget() {
    this.error = '';
    await this.#run(async () => {
      await shell.forget();
      this.host = null;
      this.status = IDLE;
    });
  }

  /** Throws the shell's message when pairing fails, for the form to show. */
  async pair(address, pin, name, key) {
    this.host = await shell.pair(address, pin, name, key);
    this.error = '';
  }

  async #refresh() {
    await this.#run(async () => {
      this.status = await shell.status();
    });
  }

  async #run(action) {
    try {
      await action();
    } catch (e) {
      this.error = String(e);
    }
  }
}

export const link = new PhoneLink();
