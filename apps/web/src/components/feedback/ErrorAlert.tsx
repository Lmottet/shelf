import type { ReactNode } from 'react';

/** A failure the User must notice, announced as it appears. */
export function ErrorAlert({ children }: Readonly<{ children: ReactNode }>) {
  return (
    <p role='alert' className='rounded-md border border-destructive/50 p-3 text-sm text-destructive'>
      {children}
    </p>
  );
}
