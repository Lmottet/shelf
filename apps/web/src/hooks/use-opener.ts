import { useRef } from 'react';

/**
 * Where the focus goes back to after an action on a row of a list: the button that opened the
 * dialog, or the page (`fallbackRef`, which outlives every row) once the row is gone.
 */
export function useOpener<Fallback extends HTMLElement>() {
  const openerRef = useRef<HTMLElement | null>(null);
  const fallbackRef = useRef<Fallback>(null);
  return {
    fallbackRef,
    remember: (opener: HTMLElement) => {
      openerRef.current = opener;
    },
    returnFocus: () => {
      (openerRef.current?.isConnected ? openerRef.current : fallbackRef.current)?.focus();
    },
    /** For a row about to leave the list, its button still there. */
    leaveRow: () => {
      fallbackRef.current?.focus();
    },
  };
}
