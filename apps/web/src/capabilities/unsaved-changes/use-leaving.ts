import { useEffect, useRef } from 'react';

/**
 * Leaves the page for what was done on it, without the unsaved form asking. A change can end after
 * the page was left: where the Admin went is where they stay.
 */
export function useLeaving() {
  const leavingRef = useRef(false);
  const isOpenRef = useRef(true);
  useEffect(() => {
    isOpenRef.current = true;
    return () => {
      isOpenRef.current = false;
    };
  }, []);
  const leave = async (go: () => Promise<unknown>) => {
    if (!isOpenRef.current) return;
    leavingRef.current = true;
    await go();
  };
  return { isLeaving: () => leavingRef.current, leave };
}
