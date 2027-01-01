/**
 * Runs `task` again and again, waiting `delay()` milliseconds after each run has finished, so a slow
 * answer never piles up calls. Returns the stop function, whose `wake()` ends the wait early: a web
 * view that has long been out of sight holds its timers back.
 */
export interface Poller {
  (): void;
  wake(): void;
}

export function poll(task: () => unknown, delay: () => number): Poller {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let waiting = false;
  let stopped = false;
  async function run() {
    waiting = false;
    try {
      await task();
    } finally {
      if (!stopped) {
        waiting = true;
        timer = setTimeout(run, delay());
      }
    }
  }
  const stop = (() => {
    stopped = true;
    waiting = false;
    clearTimeout(timer);
  }) as Poller;
  stop.wake = () => {
    if (!waiting) return;
    clearTimeout(timer);
    run();
  };
  run();
  return stop;
}
