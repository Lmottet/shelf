import { useEffect, useState } from 'react';

import { useRouter } from '@tanstack/react-router';

/** What was opened from each history entry, to give focus back to on return to it. */
const openedFrom = new Map<string, string>();

/**
 * For a list: call what it returns with the id of the link pressed. Back on that history entry, once
 * the list is loaded, that link has focus again.
 */
export function useReturnFocus(isLoaded: boolean): (elementId: string) => void {
  const router = useRouter();
  const historyKey = () => router.state.location.state.__TSR_key ?? '';
  const [returnedTo] = useState(() => openedFrom.get(historyKey()));

  useEffect(() => {
    if (!isLoaded || !returnedTo) return;
    // The router restores the scroll position: focus must not move it.
    document.querySelector<HTMLElement>(`#${CSS.escape(returnedTo)}`)?.focus({ preventScroll: true });
  }, [isLoaded, returnedTo]);

  return (elementId) => {
    openedFrom.set(historyKey(), elementId);
  };
}
