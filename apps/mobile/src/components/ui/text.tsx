// react-native-reusables `text`, copied in and owned (https://reactnativereusables.com). Web-only
// classes and roles are left out: the app is Android (and maybe iOS) only.
import * as React from 'react';

import * as Slot from '@rn-primitives/slot';
import { cva, type VariantProps } from 'class-variance-authority';
import { Text as RNText, type Role } from 'react-native';

import { cn } from '@/utils/cn';

// Faces by family, never by weight (see src/global.css): Playfair for page headings and book
// titles (h1-h3), Inter for everything else.
const textVariants = cva('font-sans text-base text-foreground', {
  variants: {
    variant: {
      default: '',
      h1: 'font-serif text-4xl leading-tight tracking-tight',
      h2: 'font-serif text-3xl leading-tight tracking-tight',
      h3: 'font-serif text-2xl leading-snug',
      h4: 'font-sans-semibold text-lg leading-snug',
      p: 'leading-7',
      lead: 'text-lg leading-7 text-muted-foreground',
      large: 'font-sans-semibold text-lg',
      small: 'font-sans-medium text-sm leading-none',
      muted: 'text-sm leading-5 text-muted-foreground',
      quote: 'font-serif-italic text-lg leading-7',
    },
  },
  defaultVariants: { variant: 'default' },
});

type TextVariantProps = VariantProps<typeof textVariants>;
type TextVariant = NonNullable<TextVariantProps['variant']>;

const ROLE: Partial<Record<TextVariant, Role>> = { h1: 'heading', h2: 'heading', h3: 'heading', h4: 'heading' };
const ARIA_LEVEL: Partial<Record<TextVariant, string>> = { h1: '1', h2: '2', h3: '3', h4: '4' };

/** Lets a parent (e.g. Button) style the Text inside it. */
const TextClassContext = React.createContext<string | undefined>(undefined);

function Text({
  className,
  asChild = false,
  variant = 'default',
  ...props
}: React.ComponentProps<typeof RNText> & TextVariantProps & React.RefAttributes<RNText> & { asChild?: boolean }) {
  const textClass = React.useContext(TextClassContext);
  const Component = asChild ? Slot.Slot : RNText;
  return (
    <Component
      className={cn(textVariants({ variant }), textClass, className)}
      role={variant ? ROLE[variant] : undefined}
      aria-level={variant ? ARIA_LEVEL[variant] : undefined}
      {...props}
    />
  );
}

export { Text, TextClassContext };
