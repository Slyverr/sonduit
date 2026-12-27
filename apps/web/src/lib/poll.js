/**
 * Runs `task` again and again, waiting `delay()` milliseconds after each run has finished, so a slow
 * answer never piles up calls. Returns the stop function, whose `wake()` ends the wait early: a web
 * view that has long been out of sight holds its timers back.
 */
export function poll(task, delay) {
  let timer;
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
  function stop() {
    stopped = true;
    waiting = false;
    clearTimeout(timer);
  }
  stop.wake = () => {
    if (!waiting) return;
    clearTimeout(timer);
    run();
  };
  run();
  return stop;
}
