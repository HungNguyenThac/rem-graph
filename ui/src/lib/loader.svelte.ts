/**
 * One read of the graph API for a screen: loads on mount, reloads when the
 * index moves or `reload()` is called, aborts the read it replaces. Call it
 * while a component initialises (it registers an `$effect`).
 */

import { ApiFailure } from './adapter';
import { live } from './live.svelte';

export function loader<T>(fetcher: (signal: AbortSignal) => Promise<T>, what: string) {
  let data = $state<T | null>(null);
  let failure = $state<string | null>(null);
  let loading = $state(true);
  let manual = $state(0);

  $effect(() => {
    void live.indexTick;
    void manual;
    const controller = new AbortController();
    loading = true;
    failure = null;
    fetcher(controller.signal)
      .then((next) => {
        data = next;
        loading = false;
      })
      .catch((error: unknown) => {
        if (controller.signal.aborted) return;
        failure = error instanceof ApiFailure ? error.message : `${what} could not be read.`;
        loading = false;
      });
    return () => controller.abort();
  });

  return {
    get data() {
      return data;
    },
    get failure() {
      return failure;
    },
    get loading() {
      return loading;
    },
    reload() {
      manual += 1;
    },
  };
}
