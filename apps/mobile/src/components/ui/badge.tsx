import * as React from 'react';

import { cva, type VariantProps } from 'class-variance-authority';
import { View } from 'react-native';

import { TextClassContext } from '@/components/ui/text';
import { cn } from '@/utils/cn';

/**
 * The pill for Tags, Formats and Reading status, the web app's `Badge` for the phone. `neutral`
 * for most labels, `primary` for the current or positive state, `highlight` for the one warm note
 * in a view (Wishlist). Put a `Text` inside: it takes the variant's colour.
 */
const badgeVariants = cva('flex-row items-center gap-1 self-start rounded-full border px-2.5 py-0.5', {
  variants: {
    variant: {
      neutral: 'border-transparent bg-secondary',
      primary: 'border-transparent bg-primary-soft',
      highlight: 'border-transparent bg-highlight-soft',
      solid: 'border-transparent bg-primary',
      outline: 'border-border',
      destructive: 'border-transparent bg-destructive',
    },
  },
  defaultVariants: { variant: 'neutral' },
});

const badgeTextVariants = cva('font-sans-medium text-xs', {
  variants: {
    variant: {
      neutral: 'text-secondary-foreground',
      primary: 'text-primary-soft-foreground',
      highlight: 'text-highlight-soft-foreground',
      solid: 'text-primary-foreground',
      outline: 'text-muted-foreground',
      destructive: 'text-destructive-foreground',
    },
  },
  defaultVariants: { variant: 'neutral' },
});

function Badge({ className, variant, ...props }: React.ComponentProps<typeof View> & VariantProps<typeof badgeVariants>) {
  return (
    <TextClassContext.Provider value={badgeTextVariants({ variant })}>
      <View className={cn(badgeVariants({ variant }), className)} {...props} />
    </TextClassContext.Provider>
  );
}

export { Badge, badgeTextVariants, badgeVariants };
