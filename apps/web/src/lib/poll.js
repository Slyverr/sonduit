/**
 * Runs `task` again and again, waiting `delay()` milliseconds after each run has finished, so a slow
 * answer never piles up calls. Returns the stop function.
 */
export function poll(task, delay) {
  let timer;
  let stopped = false;
  async function run() {
    try {
      await task();
    } finally {
      if (!stopped) timer = setTimeout(run, delay());
    }
  }
  run();
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
}
