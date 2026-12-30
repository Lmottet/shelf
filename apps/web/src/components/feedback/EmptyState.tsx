import type { ReactNode } from 'react';

interface EmptyStateProps {
  message: string;
  /** Said when it appears in answer to a search or a filter. */
  isAnnounced?: boolean;
  /** The way out: one button or link. */
  children?: ReactNode;
}

/** A page or a list with nothing to show. It keeps the left edge of the title above it. */
export function EmptyState({ message, isAnnounced = false, children }: Readonly<EmptyStateProps>) {
  return (
    <div className='flex flex-col items-start gap-4'>
      <p role={isAnnounced ? 'status' : undefined} className='text-lg'>
        {message}
      </p>
      {children}
    </div>
  );
}
