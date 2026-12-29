import { createContext, use } from 'react';

import type { Namespace } from 'i18next';
import { useTranslation } from 'react-i18next';

/**
 * The namespaces the message keys of a form belong to. A field error holds its message's key, so
 * that it follows a change of language; the fields translate it when they show it.
 */
export const FieldMessagesContext = createContext<Namespace | undefined>(undefined);

export function useFieldMessage(): (key: string | undefined, values?: Record<string, unknown>) => string | undefined {
  const { t } = useTranslation(use(FieldMessagesContext));
  // A rule answers with a key its own form typed; here it is only a string.
  const translate = t as unknown as (key: string, values?: Record<string, unknown>) => string;
  return (key, values) => (key === undefined ? undefined : translate(key, values));
}
