import { createContext, use, useCallback, useEffect, useId, useRef, type ReactNode } from 'react';

import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';

const DirtyContext = createContext<(id: string, isDirty: boolean) => void>(() => undefined);

/** Asks before the page is left while one of its forms holds something typed and not saved. */
export function DirtyProvider({ children }: Readonly<{ children: ReactNode }>) {
  const dirtyRef = useRef(new Set<string>());
  const mark = useCallback((id: string, isDirty: boolean) => {
    if (isDirty) dirtyRef.current.add(id);
    else dirtyRef.current.delete(id);
  }, []);
  return (
    <DirtyContext value={mark}>
      <UnsavedChangesGuard unsaved={() => dirtyRef.current.size > 0} />
      {children}
    </DirtyContext>
  );
}

/** Says whether this form holds something not saved. The answer is returned for a form that reports by callback. */
export function useDirty(isDirty = false): (isDirty: boolean) => void {
  const mark = use(DirtyContext);
  const id = useId();
  const report = useCallback(
    (isNext: boolean) => {
      mark(id, isNext);
    },
    [mark, id],
  );
  useEffect(() => {
    report(isDirty);
    return () => {
      report(false);
    };
  }, [report, isDirty]);
  return report;
}
