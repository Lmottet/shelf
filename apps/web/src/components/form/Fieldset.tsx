import { useId, type ReactNode } from 'react';

import { useFieldMessage } from './field-messages';

/** Boxes or radios under one legend, with what is wrong with the choice. */
export function Fieldset({ legend, error, children }: Readonly<{ legend: string; error: string | undefined; children: ReactNode }>) {
  const id = useId();
  const message = useFieldMessage();
  return (
    <fieldset className='flex flex-col gap-2' aria-describedby={error === undefined ? undefined : `${id}-error`}>
      <legend className='mb-2 text-sm font-medium'>{legend}</legend>
      {children}
      {error === undefined ? null : (
        <p id={`${id}-error`} className='text-sm text-destructive'>
          {message(error)}
        </p>
      )}
    </fieldset>
  );
}
