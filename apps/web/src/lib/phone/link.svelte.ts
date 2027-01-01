// The paired computer and the link to it.
import {
  SMART_IDLE,
  confirmSilence,
  effectiveAudio,
  needsEchoCancel,
  normalizeSmart,
  onHeadphonesGone,
  smartNotices,
  smartReasons,
} from '../audio-policy.ts';
import type { SmartAudio } from '../audio-policy.ts';
import { microphoneAllowed, watchAudio, watchHeadset } from '../native.ts';
import { shrinkPicture } from '../picture.ts';
import { poll, type Poller } from '../poll.ts';
import * as shell from '../shell.ts';
import type { AudioProfile, Computers, LinkStatus, MediaAction } from '../shell.ts';
import { coverCache } from './covers.ts';
import { pictureKeeper, type KeptPictures } from './pictures.ts';
import { loadPrefs, savePrefs, type PhonePrefs } from './prefs.ts';
import { createPressed } from './pressed.ts';
import { connectionState, selectedName } from './view.ts';

const IDLE: LinkStatus = {
  running: false,
  linked: false,
  dismissed: false,
  devicesRefused: false,
  roundTripMs: 0,
  overUsb: null,
  microphoneLevel: 0,
  microphoneSilent: false,
  speakerLevel: 0,
  media: null,
  picture: null,
  link: null,
};

/** A `data:` address, which the notification can read too; a `blob:` one only the web view can. */
const dataAddress = (blob: Blob): Promise<string> =>
  new Promise((resolve) => {
    const reader = new FileReader();
    reader.onload = () => resolve(typeof reader.result === 'string' ? reader.result : '');
    reader.onerror = () => resolve('');
    reader.readAsDataURL(blob);
  });
const withCover = coverCache(shell.cover, dataAddress, () => {});
const NO_ANSWER_MS = 8000;
/** Between looks at the link: fast enough for moving bars, or for what else changes. */
const METERING_MS = 80;
const WATCHING_MS = 400;
/** After a press on the player, also out of sight, where the notification shows what came of it. */
const ANSWERING_MS = 200;

export interface HeadsetEvent {
  attached: boolean;
  worn: boolean;
  bluetooth: boolean;
}

class PhoneLink {
  /** The paired computers and the selected one's id, undefined until known. */
  computers = $state<Computers | undefined>(undefined);
  /** The selected computer's name; null when not paired, undefined until known. */
  host = $derived(selectedName(this.computers));
  /** The pictures of the computers' users, `{ image }` by computer id. */
  pictures = $state.raw<KeptPictures>({});
  #pictures = pictureKeeper(localStorage, shell.cover, shrinkPicture, (all) => (this.pictures = all));
  /** The selected computer's, as an address to show. */
  picture = $derived(this.computers?.selected ? this.pictures[this.computers.selected]?.image : undefined);
  status = $state<LinkStatus>(IDLE);
  prefs = $state<PhonePrefs>(loadPrefs(localStorage));
  error = $state('');
  opening = $state(false);
  /** The computer has asked this phone to connect. */
  asked = $state(false);
  state = $derived(connectionState(this.status, this.opening));
  /** What the computer has switched off for this phone. */
  micBlocked = $derived(Boolean(this.status.media?.micBlocked));
  speakerBlocked = $derived(Boolean(this.status.media?.speakerBlocked));
  /** Connecting for so long that the computer is probably not going to answer. */
  unanswered = $state(false);
  #connectingSince = 0;
  /** The user has allowed the app to record. */
  micAllowed = $state(microphoneAllowed());
  /** What else the phone is doing with audio, as smart audio last heard. */
  smart = $state<SmartAudio>(SMART_IDLE);
  /** The phone plays into a headset, so its microphone does not hear the computer. */
  #headset = false;
  /** Headphones or another output are attached to the phone. */
  #attached = false;
  /** They were taken away, which turned the speaker off until they are back. */
  unplugged = $state(false);
  /** The phone plays over Bluetooth, which adds delay the app cannot take away. */
  bluetooth = $state(false);
  /** `smart` as far as our own capture bears it out. */
  #held = $derived(confirmSilence(this.smart, this.status.microphoneSilent));
  /** A message about something that just happened, shown for a while. */
  flash = $state('');
  /** What is wrong with the link as a whole, as message keys. */
  linkNotices = $derived([
    // The phone's own audio failing is not the computer failing to answer.
    ...(this.status.devicesRefused ? ['live.devicesHint'] : this.unanswered ? ['live.noAnswerHint'] : []),
    ...(this.flash ? [this.flash] : []),
  ]);
  #micRefused = $derived(!this.micAllowed && this.prefs.micEnabled && !this.micBlocked);
  /** Why each channel does not carry sound as it is switched, as a message key or ''. */
  reasons = $derived.by(() => {
    const smart = this.state === 'connected' ? smartReasons(this.#held, this.#allowedSwitches()) : null;
    return {
      mic: this.#micRefused ? 'live.micPermissionHint' : (smart?.mic ?? ''),
      speaker: this.unplugged ? 'smart.noisy' : (smart?.speaker ?? ''),
    };
  });
  /** All of it in one list, most important first, for the notification. */
  notices = $derived([
    ...this.linkNotices,
    ...(this.#micRefused ? ['live.micPermissionHint'] : []),
    ...(this.unplugged ? ['smart.noisy'] : []),
    ...(this.state === 'connected' ? smartNotices(this.#held, this.#allowedSwitches()) : []),
  ]);
  #flashTimer: ReturnType<typeof setTimeout> | undefined;
  #watching: Poller | undefined;
  #pressed = createPressed();

  /** Returns the function that stops watching the link. */
  start() {
    this.#run(() => this.#reload());
    this.tune();
    watchHeadset();
    // Fast enough for the meters while there is something to meter; status() also reopens audio
    // devices Android has taken away, so it keeps running, slowly, the rest of the time.
    const watching = poll(
      () => this.#refresh(),
      () => {
        const visible = this.status.running && document.visibilityState === 'visible';
        if (visible && this.prefs.meters) return METERING_MS;
        if (this.#pressed.waiting()) return ANSWERING_MS;
        return visible ? WATCHING_MS : 1000;
      }
    );
    this.#watching = watching;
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

  /** Looks at the link now. The phone asks for it while the app is out of sight. */
  look() {
    this.#watching?.wake();
  }

  /** The switches as far as the computer lets them count, so nothing explains a blocked one twice. */
  #allowedSwitches() {
    const { micEnabled, spkEnabled } = this.prefs;
    return { micEnabled: micEnabled && !this.micBlocked, spkEnabled: spkEnabled && !this.speakerBlocked };
  }

  /** Saves the channel switches and volumes and hands them to the audio engine. */
  apply() {
    if (this.prefs.spkEnabled) this.unplugged = false;
    savePrefs(localStorage, this.prefs);
    const blocked = { mic: this.micBlocked, speaker: this.speakerBlocked };
    const { micEnabled, spkEnabled, micGain, spkGain } = effectiveAudio(this.prefs, this.#held, blocked);
    // A short pause by smart audio listens on, but a call needs the microphone for itself.
    const inCall = this.#held.micWhy === 'call';
    const record = this.prefs.micEnabled && !this.micBlocked && this.micAllowed && !inCall;
    const echoCancel = needsEchoCancel(this.prefs, {
      speakerBlocked: this.speakerBlocked,
      headset: this.#headset,
    });
    return this.#run(() => shell.setAudio(micEnabled, spkEnabled, micGain, spkGain, record, echoCancel));
  }

  /** What the phone plays into has changed. */
  headsetChanged({ attached, worn, bluetooth }: HeadsetEvent) {
    const returned = attached && !this.#attached && this.unplugged;
    this.#attached = attached;
    this.bluetooth = bluetooth;
    if (!returned && worn === this.#headset) return;
    this.#headset = worn;
    if (returned) this.prefs.spkEnabled = true;
    this.apply();
  }

  /** Flips the `'mic'` or `'speaker'` switch, as Live's does; not one the computer has blocked. */
  toggle(channel: 'mic' | 'speaker') {
    const [pref, blocked] =
      channel === 'mic' ? (['micEnabled', this.micBlocked] as const) : (['spkEnabled', this.speakerBlocked] as const);
    if (blocked) return;
    this.prefs[pref] = !this.prefs[pref];
    return this.apply();
  }

  /** Starts or stops making way for what else the phone is doing. */
  watchSmartAudio(on: boolean) {
    watchAudio(on);
    if (!on) this.heard(SMART_IDLE);
  }

  /** A report from the phone. */
  heard(report: unknown) {
    const next = normalizeSmart(report);
    const keys = Object.keys(next) as (keyof SmartAudio)[];
    if (keys.every((key) => next[key] === this.smart[key])) return;
    this.smart = next;
    this.apply();
  }

  audioEvent(name: string) {
    if (name === 'noisy') {
      const { mute, pause } = onHeadphonesGone(this.prefs.headphonesGone, {
        heard: this.status.running && this.prefs.spkEnabled && !this.speakerBlocked,
        canControl: this.status.media?.canControl,
      });
      if (pause) this.pressMedia('pause');
      if (!mute) return;
      this.prefs.spkEnabled = false;
      this.unplugged = true;
      this.apply();
    } else if (name === 'lowBattery') {
      this.#show('smart.lowBattery');
    }
  }

  #show(message: string) {
    this.flash = message;
    clearTimeout(this.#flashTimer);
    this.#flashTimer = setTimeout(() => (this.flash = ''), 9000);
  }

  /** Saves the profile and hands it to the audio engine; the echo canceller depends on it too. */
  async tune(profile?: AudioProfile) {
    if (profile) this.prefs.profile = profile;
    await this.#run(() => shell.setProfile(this.prefs.profile));
    await this.apply();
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

  async pressMedia(action: MediaAction) {
    this.status.media = this.#pressed.press(this.status.media, action);
    await this.#run(() => shell.media(action));
    this.look();
  }

  /** Selects another computer, which ends any link. */
  async select(id: string) {
    this.error = '';
    this.asked = false;
    await this.#run(async () => {
      await shell.select(id);
      this.status = IDLE;
      await this.#reload();
    });
  }

  async connectTo(id: string) {
    if (id !== this.computers?.selected) await this.select(id);
    await this.connect();
  }

  async forget(id: string) {
    this.error = '';
    await this.#run(async () => {
      if (id === this.computers?.selected) this.status = IDLE;
      await shell.forget(id);
      this.#pictures.forget(id);
      await this.#reload();
    });
  }

  /** Throws the shell's message when pairing fails, for the form to show. */
  async pair(address: string, pin: string, name: string, key: string) {
    await shell.pair(address, pin, name, key);
    this.error = '';
    this.status = IDLE;
    await this.#reload();
  }

  async #reload() {
    this.computers = await shell.computers();
  }

  async #announce() {
    if (!this.host || this.status.running || document.visibilityState !== 'visible') return;
    const asking = await shell.announce().catch(() => null);
    if (!asking || this.status.running) return;
    // The one asking is selected, so that Connect is for it. Kept until acted on: it asks once.
    if (asking !== this.computers?.selected) await this.select(asking);
    this.asked = true;
  }

  async #refresh() {
    await this.#run(async () => {
      const status = await shell.status();
      const before = this.#holds();
      this.status = { ...status, media: this.#pressed.applyTo(withCover(status.media)) };
      if (status.picture) this.#pictures.told(status.picture);
      this.micAllowed = microphoneAllowed();
      if (before !== this.#holds()) this.apply();
      this.#watchForAnswer();
    });
  }

  /** What the status says is holding a channel back, to notice it changing. */
  #holds() {
    return `${this.micBlocked} ${this.speakerBlocked} ${this.#held.mic} ${this.micAllowed}`;
  }

  #watchForAnswer() {
    if (this.state !== 'connecting') this.#connectingSince = 0;
    else this.#connectingSince ||= Date.now();
    this.unanswered = this.#connectingSince > 0 && Date.now() - this.#connectingSince > NO_ANSWER_MS;
  }

  async #run(action: () => unknown) {
    try {
      await action();
    } catch (e) {
      this.error = String(e);
    }
  }
}

export const link = new PhoneLink();
