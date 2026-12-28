import { useEffect } from 'react';

/** Names the page in the tab, the history and to a screen reader, while it is shown. */
export function useDocumentTitle(title: string) {
  useEffect(() => {
    document.title = `${title} · Hexbound`;
    return () => {
      document.title = 'Hexbound';
    };
  }, [title]);
}
