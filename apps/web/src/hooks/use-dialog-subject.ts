import { useState } from 'react';

/**
 * What a dialog is about, apart from whether it is open: the subject stays after closing, so that
 * the dialog reads the same while it fades out. `opening` tells one opening from the next.
 */
export function useDialogSubject<Subject>() {
  const [state, setState] = useState<{ subject: Subject; opening: number; isOpen: boolean } | null>(null);

  return {
    subject: state?.subject,
    opening: state?.opening ?? 0,
    isOpen: state?.isOpen ?? false,
    open: (subject: Subject) => {
      setState((last) => ({ subject, opening: (last?.opening ?? 0) + 1, isOpen: true }));
    },
    /** With an `opening`, only if that one is still the one shown: an answer may come late. */
    close: (opening?: number) => {
      setState((last) => (last && (opening === undefined || opening === last.opening) ? { ...last, isOpen: false } : last));
    },
  };
}
