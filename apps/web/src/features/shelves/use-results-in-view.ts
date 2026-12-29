import { useLayoutEffect, useRef } from 'react';

/**
 * Brings the first results back up under the stuck toolbar after `ask`, which the toolbar alone
 * calls: coming back to the list keeps its place. `asked` says what the list was asked for.
 */
export function useResultsInView(asked: string) {
  const isAskedRef = useRef(false);
  const resultsRef = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const results = resultsRef.current;
    const toolbar = results?.previousElementSibling;
    if (!results || !toolbar || !isAskedRef.current) return;
    isAskedRef.current = false;
    const above = results.getBoundingClientRect().top - toolbar.getBoundingClientRect().bottom;
    if (above < 0) window.scrollBy(0, above);
  }, [asked]);
  return {
    resultsRef,
    ask: () => {
      isAskedRef.current = true;
    },
  };
}
