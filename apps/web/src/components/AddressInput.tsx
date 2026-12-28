import { useState, type ComponentProps } from 'react';

import { Input } from '@/components/ui/input';

type AddressInputProps = Omit<ComponentProps<typeof Input>, 'value' | 'onChange' | 'onBlur'> & {
  /** What the address holds. */
  value: string;
  onChange: (value: string) => void;
};

/** A field whose text is kept in the address. */
export function AddressInput({ value, onChange, ...props }: Readonly<AddressInputProps>) {
  // The address changes after the keystroke: the field holds what was typed until it is left, so
  // that the cursor stays where it is.
  const [draft, setDraft] = useState<string | null>(null);
  return (
    <Input
      {...props}
      value={draft ?? value}
      onBlur={() => {
        setDraft(null);
      }}
      onChange={(event) => {
        setDraft(event.target.value);
        onChange(event.target.value);
      }}
    />
  );
}
