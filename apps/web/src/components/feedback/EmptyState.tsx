import type { ReactNode } from 'react';

interface EmptyStateProps {
  message: string;
  /** Said when it appears in answer to a search or a filter. */
  isAnnounced?: boolean;
  /** The way out: one button or link. */
  children?: ReactNode;
}

/** A page or a list with nothing to show. */
export function EmptyState({ message, isAnnounced = false, children }: Readonly<EmptyStateProps>) {
  return (
    <div className='flex flex-col items-center gap-4 py-16 text-center'>
      <p role={isAnnounced ? 'status' : undefined} className='text-lg'>
        {message}
      </p>
      {children}
    </div>
  );
}
