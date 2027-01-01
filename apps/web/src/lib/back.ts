/**
 * Android's Back button goes back in the web history when there is one and leaves the app otherwise.
 * So each thing Back should close (a sheet, a tab other than the first) gets one history entry.
 */
interface HistoryLike {
  pushState(data: unknown, unused: string): void;
  go(delta: number): void;
}

export function createBackStack(history: HistoryLike, onBack: () => void) {
  let depth = 0;
  let ignore = 0;
  return {
    /** Matches the history to the number of things currently open. */
    sync(open: number) {
      for (; depth < open; depth++) history.pushState(null, '');
      if (open < depth) {
        // Closed from the UI: drop the entries without reporting it as a Back press.
        ignore++;
        history.go(open - depth);
        depth = open;
      }
    },
    /** Call on every `popstate`. */
    popped() {
      if (ignore > 0) {
        ignore--;
      } else if (depth > 0) {
        depth--;
        onBack();
      }
    },
  };
}
