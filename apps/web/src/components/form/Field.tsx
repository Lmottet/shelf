import type { ReactNode } from 'react';

import type { ControllerProps, ControllerRenderProps, FieldPath, FieldValues } from 'react-hook-form';

import { FormControl, FormDescription, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';

import { useFieldMessage } from './field-messages';

type FieldProps<Values extends FieldValues, Name extends FieldPath<Values>> = Omit<ControllerProps<Values, Name>, 'render'> & {
  label: string;
  description?: string;
  /** The one control of the field, given what holds its value. */
  children: (field: ControllerRenderProps<Values, Name>) => ReactNode;
};

/** One labelled control of a form, with its hint and what is wrong with it. */
export function Field<Values extends FieldValues, Name extends FieldPath<Values>>({
  label,
  description,
  children,
  ...controller
}: Readonly<FieldProps<Values, Name>>) {
  const message = useFieldMessage();
  return (
    <FormField
      {...controller}
      render={({ field, fieldState }) => (
        <FormItem>
          <FormLabel>{label}</FormLabel>
          <FormControl>{children(field)}</FormControl>
          {description === undefined ? null : <FormDescription>{description}</FormDescription>}
          <FormMessage>{message(fieldState.error?.message)}</FormMessage>
        </FormItem>
      )}
    />
  );
}
