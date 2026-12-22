// The paired computer and the link to it.
import { SMART_IDLE, effectiveAudio, normalizeSmart, smartNotices } from '../audio-policy.js';
import { watchAudio } from '../native.js';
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
  link: null,
};

class PhoneLink {
  /** The computer's name; null when not paired, undefined until known. */
  host = $state();
  status = $state(IDLE);
  prefs = $state(loadPrefs(localStorage));
  error = $state('');
  opening = $state(false);
  /** The computer has asked this phone to connect. */
  asked = $state(false);
  state = $derived(connectionState(this.status, this.opening));
  /** What else the phone is doing with audio, as smart audio last heard. */
  smart = $state(SMART_IDLE);
  /** A message about something that just happened, shown for a while. */
  flash = $state('');
  /** Why audio is paused or lowered, as message keys. */
  notices = $derived([
    ...(this.flash ? [this.flash] : []),
    ...(this.state === 'connected' ? smartNotices(this.smart, this.prefs) : []),
  ]);
  #flashTimer;

  /** Returns the function that stops watching the link. */
  start() {
    this.#run(async () => {
      this.host = await shell.paired();
    });
    this.apply();
    this.tune();
    // Fast enough for the meters while there is something to meter; status() also reopens audio
    // devices Android has taken away, so it keeps running, slowly, the rest of the time.
    const watching = poll(
      () => this.#refresh(),
      () => (this.status.running && document.visibilityState === 'visible' ? 80 : 1000)
    );
    // While the app is on screen and idle, the computer is told it could ask for a connection.
    const announcing = poll(
      () => this.#announce(),
      () => 5000
    );
    return () => {
      watching();
      announcing();
    };
  }

  /** Saves the channel switches and volumes and hands them to the audio engine. */
  apply() {
    savePrefs(localStorage, this.prefs);
    const { micEnabled, spkEnabled, micGain, spkGain } = effectiveAudio(this.prefs, this.smart);
    return this.#run(() => shell.setAudio(micEnabled, spkEnabled, micGain, spkGain));
  }

  /** Starts or stops making way for what else the phone is doing. */
  watchSmartAudio(on) {
    watchAudio(on);
    if (!on) this.heard(SMART_IDLE);
  }

  /** A report from the phone. */
  heard(report) {
    const next = normalizeSmart(report);
    if (Object.keys(next).every((key) => next[key] === this.smart[key])) return;
    this.smart = next;
    this.apply();
  }

  audioEvent(name) {
    if (name === 'noisy') {
      // Headphones came out: the computer's sound must not start blasting from the phone.
      if (!this.prefs.spkEnabled) return;
      this.prefs.spkEnabled = false;
      this.apply();
      this.#show('smart.noisy');
    } else if (name === 'lowBattery') {
      this.#show('smart.lowBattery');
    }
  }

  #show(message) {
    this.flash = message;
    clearTimeout(this.#flashTimer);
    this.#flashTimer = setTimeout(() => (this.flash = ''), 9000);
  }

  /** Saves the Audio screen's choices and hands them to the audio engine. */
  tune() {
    savePrefs(localStorage, this.prefs);
    const { profile, echoCancel, exclusive } = this.prefs;
    return this.#run(() => shell.setTuning(profile, echoCancel, exclusive));
  }

  async connect() {
    this.asked = false;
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

  async #announce() {
    if (!this.host || this.status.running || document.visibilityState !== 'visible') return;
    // Kept until acted on: the computer says it only once.
    if (await shell.announce().catch(() => false)) this.asked = true;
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
