// What the app has to say to the user, wherever they are in it. Any part of it can: the shell shows all
// of it in one place, over the bottom of the screen (components/layout/Messages.svelte).
import { untrack } from 'svelte';

export interface AppMessage {
  text: string;
  tone?: 'danger' | 'warning' | 'info' | 'success' | 'muted' | 'primary';
  brief?: boolean;
}

const same = (a: AppMessage[], b: AppMessage[]) => JSON.stringify(a) === JSON.stringify(b);

class Messages {
  /** What each part of the app says now. */
  #said = $state.raw<Record<string, AppMessage[]>>({});
  /** The texts the user has closed, until they stop being said. */
  #closed = $state.raw<string[]>([]);

  /** To show, oldest part first. */
  get shown() {
    return this.#all().filter(({ text }) => !this.#closed.includes(text));
  }

  /**
   * Everything `from` has to say from now on, as `{ text, tone, brief }` with a tone of `Notice`: a
   * message goes when it is left out. A `brief` one also goes by itself, for what needs no action.
   */
  say(from: string, messages: AppMessage[]) {
    // Called from effects, which must not run again for what they change here.
    untrack(() => {
      if (same(this.#said[from] ?? [], messages)) return;
      this.#said = { ...this.#said, [from]: messages };
      this.#closed = this.#closed.filter((closed) => this.#all().some(({ text }) => text === closed));
    });
  }

  close(text: string) {
    this.#closed = [...this.#closed, text];
  }

  #all() {
    return Object.values(this.#said).flat();
  }
}

export const messages = new Messages();
