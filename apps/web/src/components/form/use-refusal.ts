import { useEffect } from 'react';

import type { FieldPath, FieldValues, UseFormSetError } from 'react-hook-form';

/** A refusal of the API that is about one field, with its message's key. */
export interface Refusal<Values extends FieldValues> {
  field: FieldPath<Values>;
  message: string;
}

/**
 * Puts a refusal that is about a field under it, and focus there. Returns the error left to say
 * elsewhere: none where a field says it.
 */
export function useRefusal<Values extends FieldValues>(
  { setError }: { setError: UseFormSetError<Values> },
  error: Error | null,
  refusalOf: (error: Error) => Refusal<Values> | undefined,
  { shouldFocus = true }: { shouldFocus?: boolean } = {},
): Error | null {
  const refusal = error ? refusalOf(error) : undefined;
  const field = refusal?.field;
  const message = refusal?.message;
  // `error` too: the same refusal of another save is placed again.
  useEffect(() => {
    if (field && message) setError(field, { message }, { shouldFocus });
  }, [error, field, message, setError, shouldFocus]);
  return refusal ? null : error;
}
