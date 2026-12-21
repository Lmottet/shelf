import type { ReactNode } from 'react';

/** A failure the User must notice, announced as it appears. */
export function ErrorAlert({ children }: Readonly<{ children: ReactNode }>) {
  return (
    <p role='alert' className='border-destructive/50 text-destructive rounded-md border p-3 text-sm'>
      {children}
    </p>
  );
}
