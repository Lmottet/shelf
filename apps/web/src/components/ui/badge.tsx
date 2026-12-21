import * as React from 'react';

import { cva, type VariantProps } from 'class-variance-authority';
import { Slot } from 'radix-ui';

import { cn } from '@/lib/utils';

/**
 * shadcn `badge`, restyled as the pill Shelf uses for Tags, Formats and Reading status.
 * `neutral` for most labels, `primary` for the current or positive state (reading, owned),
 * `highlight` for the one warm note in a view (Wishlist). Soft fills: a badge never shouts.
 */
const badgeVariants = cva(
  'inline-flex w-fit shrink-0 items-center justify-center gap-1 overflow-hidden rounded-full border px-2.5 py-0.5 text-xs font-medium whitespace-nowrap transition-[color,background-color,border-color] duration-150 focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background focus-visible:outline-none [&>svg]:pointer-events-none [&>svg]:size-3',
  {
    variants: {
      variant: {
        neutral: 'border-transparent bg-secondary text-secondary-foreground [a&]:hover:bg-border',
        primary: 'border-transparent bg-primary-soft text-primary-soft-foreground',
        highlight: 'border-transparent bg-highlight-soft text-highlight-soft-foreground',
        solid: 'border-transparent bg-primary text-primary-foreground',
        outline: 'border-border text-muted-foreground [a&]:hover:bg-accent [a&]:hover:text-accent-foreground',
        destructive: 'border-transparent bg-destructive text-destructive-foreground',
      },
    },
    defaultVariants: { variant: 'neutral' },
  },
);

function Badge({
  className,
  variant,
  asChild = false,
  ...props
}: React.ComponentProps<'span'> & VariantProps<typeof badgeVariants> & { asChild?: boolean }) {
  const Comp = asChild ? Slot.Root : 'span';
  return <Comp data-slot='badge' className={cn(badgeVariants({ variant }), className)} {...props} />;
}

export { Badge, badgeVariants };
