import { useEffect, useState } from 'react';

import { useRouter } from '@tanstack/react-router';

/** The element opened from each history entry, to give focus back to on return to it. */
const openedFrom = new Map<string, string>();

/** Gives focus back to the link a book was opened by. Call what it returns with that link's id. */
export function useReturnToOpened(isLoaded: boolean) {
  const router = useRouter();
  const historyKey = () => router.state.location.state.__TSR_key ?? '';
  const [returnedTo] = useState(() => openedFrom.get(historyKey()));

  useEffect(() => {
    if (!isLoaded || !returnedTo) return;
    // The router restores the scroll position: focus must not move it.
    document.querySelector<HTMLElement>(`#${returnedTo}`)?.focus({ preventScroll: true });
  }, [isLoaded, returnedTo]);

  return (elementId: string) => {
    openedFrom.set(historyKey(), elementId);
  };
}
