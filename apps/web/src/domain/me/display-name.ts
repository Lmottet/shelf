import { displayNameRefusalMessageKey, validateDisplayName } from '@shelf/shared';

/** The shared rule, as a form rule: true, or the key of what is wrong. */
export function checkDisplayName(value: string): true | ReturnType<typeof displayNameRefusalMessageKey> {
  const check = validateDisplayName(value);
  return check.ok || displayNameRefusalMessageKey({ reason: check.reason });
}
