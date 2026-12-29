import { useLayoutEffect, useSyncExternalStore } from 'react';

/** How many large ones are on the page: while there is one, the frame's stays away. */
let count = 0;
const listeners = new Set<() => void>();

function add(step: 1 | -1) {
  count += step;
  for (const tell of listeners) tell();
}

function subscribe(tell: () => void) {
  listeners.add(tell);
  return () => {
    listeners.delete(tell);
  };
}

/** For a large one: while its caller is on the page, it is the only Proxy there. */
export function useStandsAlone() {
  // Before the browser paints, so that two are never seen.
  useLayoutEffect(() => {
    add(1);
    return () => {
      add(-1);
    };
  }, []);
}

export const useIsLargeOnPage = () => useSyncExternalStore(subscribe, () => count > 0);
