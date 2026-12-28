// react-native-reusables `input`, copied in and owned (https://reactnativereusables.com). Web-only
// classes (focus-visible, selection, file inputs) are left out: the app is Android (and maybe iOS) only.
import * as React from 'react';

import { TextInput } from 'react-native';

import { cn } from '@/utils/cn';

function Input({ className, ...props }: React.ComponentProps<typeof TextInput>) {
  return (
    <TextInput
      className={cn(
        'flex h-11 w-full min-w-0 flex-row items-center rounded-lg border border-input bg-card px-3 py-1 font-sans text-base leading-5 text-foreground shadow-sm shadow-black/5',
        props.editable === false && 'opacity-50',
        className,
      )}
      {...props}
    />
  );
}

export { Input };
