import type { ParseKeys } from 'i18next';

/**
 * A key of this section's strings. A field translates its message from a plain string, so a rule
 * names its keys with this type for the compiler to check them.
 */
export type MessageKey = ParseKeys<'discord'>;
