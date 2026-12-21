// react-native-reusables `button`, copied in and owned (https://reactnativereusables.com). Web-only
// classes (hover, focus-visible, cursor) are left out: the app is Android (and maybe iOS) only.
import * as React from 'react';

import { cva, type VariantProps } from 'class-variance-authority';
import { Pressable } from 'react-native';

import { TextClassContext } from '@/components/ui/text';
import { cn } from '@/lib/cn';

const buttonVariants = cva('shrink-0 flex-row items-center justify-center gap-2 rounded-md', {
  variants: {
    variant: {
      default: 'bg-primary shadow-sm shadow-black/5 active:bg-primary/90',
      destructive: 'bg-destructive shadow-sm shadow-black/5 active:bg-destructive/90',
      outline: 'border border-border bg-background shadow-sm shadow-black/5 active:bg-accent',
      secondary: 'bg-secondary shadow-sm shadow-black/5 active:bg-secondary/80',
      ghost: 'active:bg-accent',
      link: '',
    },
    size: {
      default: 'h-10 px-4 py-2',
      sm: 'h-9 gap-1.5 rounded-md px-3',
      lg: 'h-11 rounded-md px-6',
      icon: 'h-10 w-10',
    },
  },
  defaultVariants: { variant: 'default', size: 'default' },
});

const buttonTextVariants = cva('text-sm font-medium text-foreground', {
  variants: {
    variant: {
      default: 'text-primary-foreground',
      destructive: 'text-white',
      outline: 'active:text-accent-foreground',
      secondary: 'text-secondary-foreground',
      ghost: '',
      link: 'text-primary active:underline',
    },
    size: { default: '', sm: '', lg: '', icon: '' },
  },
  defaultVariants: { variant: 'default', size: 'default' },
});

type ButtonProps = React.ComponentProps<typeof Pressable> & React.RefAttributes<typeof Pressable> & VariantProps<typeof buttonVariants>;

function Button({ className, variant, size, ...props }: ButtonProps) {
  return (
    <TextClassContext.Provider value={buttonTextVariants({ variant, size })}>
      <Pressable
        className={cn(props.disabled && 'opacity-50', buttonVariants({ variant, size }), className)}
        role='button'
        accessibilityState={{ disabled: !!props.disabled }}
        {...props}
      />
    </TextClassContext.Provider>
  );
}

export { Button, buttonTextVariants, buttonVariants };
export type { ButtonProps };
