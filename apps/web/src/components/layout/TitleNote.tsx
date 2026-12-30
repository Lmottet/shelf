import { createContext, use, type ReactNode } from 'react';
import { createPortal } from 'react-dom';

const TitleNoteContext = createContext<HTMLElement | null>(null);

export const TitleNoteSlot = TitleNoteContext.Provider;

/** Puts its children in the rest of the row of the title of the `SectionWithTabs` around the page. */
export function TitleNote({ children }: Readonly<{ children: ReactNode }>) {
  const slot = use(TitleNoteContext);
  return slot ? createPortal(children, slot) : null;
}
