import { createContext, use, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

const Slot = createContext<HTMLElement | null>(null);

export const TitleNoteSlot = Slot.Provider;

/** Puts its children beside the title of the `SectionWithTabs` around the page. */
export function TitleNote({ children }: Readonly<{ children: ReactNode }>) {
  const slot = use(Slot);
  return slot ? createPortal(children, slot) : null;
}
