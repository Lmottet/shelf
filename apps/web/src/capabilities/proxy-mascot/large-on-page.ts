import { useId, useLayoutEffect, useState } from 'react';

/** The large ones on the page: while there is one, the frame's stays away. */
const largeIds = new Set<string>();
const listeners = new Set<() => void>();

function tellAll() {
  for (const listener of listeners) listener();
}

/** `tell` hears how things stand at once, then at each change. */
function watch(tell: (isLarge: boolean) => void) {
  const listener = () => {
    tell(largeIds.size > 0);
  };
  listeners.add(listener);
  listener();
  return () => {
    listeners.delete(listener);
  };
}

/** For a large one: while its caller is on the page, it is the only Proxy there. */
export function useStandsAlone() {
  const id = useId();
  useLayoutEffect(() => {
    largeIds.add(id);
    tellAll();
    return () => {
      largeIds.delete(id);
      tellAll();
    };
  }, [id]);
}

export function useIsLargeOnPage() {
  const [isLarge, setIsLarge] = useState(false);
  // Layout effects, here and above, so that two are never painted even when both arrive at once, as
  // at a wrong address loaded directly. `useSyncExternalStore` would start listening after the paint.
  useLayoutEffect(() => watch(setIsLarge), []);
  return isLarge;
}
