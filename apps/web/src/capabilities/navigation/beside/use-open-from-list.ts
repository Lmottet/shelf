import { useEffect, useState, type ReactNode } from 'react';

import { useRouter } from '@tanstack/react-router';

import { useBeside, type Picked } from './Beside';

/** What was opened from each history entry, to give focus back to on return to it. */
const openedFrom = new Map<string, string>();

/** The list to keep beside what is opened from it, where it has one. */
interface KeptList {
  entries: ReactNode;
  /** The addresses its entries lead to, by their start. */
  under: string;
  /** The entry pressed, where the list may hold its address twice. */
  picked?: Picked;
}

/**
 * For a list: call what it returns with the id of the link pressed. Back on that history entry, once
 * the list is loaded, that link has focus again.
 */
export function useOpenFromList(isLoaded: boolean): (linkId: string, beside?: KeptList) => void {
  const router = useRouter();
  const { keep } = useBeside();
  const historyKey = () => router.state.location.state.__TSR_key ?? '';
  const [returnedTo] = useState(() => openedFrom.get(historyKey()));

  useEffect(() => {
    if (!isLoaded || !returnedTo) return;
    // The router restores the scroll position: focus must not move it.
    document.querySelector<HTMLElement>(`#${CSS.escape(returnedTo)}`)?.focus({ preventScroll: true });
  }, [isLoaded, returnedTo]);

  return (linkId, beside) => {
    openedFrom.set(historyKey(), linkId);
    if (beside) keep(beside.entries, beside.under, beside.picked);
  };
}
