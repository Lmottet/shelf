import * as React from 'react';

import { cn } from '@/utils/cn';

function Input({
  className,
  type,
  isTouchSized = false,
  ...props
}: React.ComponentProps<'input'> & {
  /** 44 px on a phone, the least a finger hits well. */
  isTouchSized?: boolean;
}) {
  return (
    <input
      type={type}
      data-slot='input'
      className={cn(
        'h-9 w-full min-w-0 rounded-lg border border-input bg-card px-3 py-1 text-base shadow-xs transition-[color,border-color,box-shadow] duration-150 outline-none selection:bg-primary/20 selection:text-foreground file:inline-flex file:h-7 file:border-0 file:bg-transparent file:text-sm file:font-medium file:text-foreground placeholder:text-muted-foreground disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50 md:text-sm',
        'focus-visible:border-ring focus-visible:ring-1 focus-visible:ring-ring',
        'aria-invalid:border-destructive aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40',
        isTouchSized && 'max-sm:h-11',
        className,
      )}
      {...props}
    />
  );
}

export { Input };
