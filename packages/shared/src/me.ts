import type { Me } from '@shelf/contract/model';

import { ApiError } from './api-error';

/** The API's limit (apps/api/src/users.rs `MAX_NAME_CHARS`), in characters (code points); rule-examples.json holds both to it. */
export const DISPLAY_NAME_MAX_LENGTH = 40;

export type DisplayNameProblem = 'empty' | 'too_long' | 'control_characters';

export type DisplayNameCheck = { ok: true; value: string } | { ok: false; reason: DisplayNameProblem };

const whitespace = /^\p{White_Space}$/u;
const controlCharacter = /\p{Cc}/u;

/** Rust's `str::trim`: strips Unicode White_Space, a slightly different set from JS `trim()` (U+0085 in, U+FEFF out). */
function trimLikeRust(input: string): string {
  // Code points, not UTF-16 units, like Rust's chars.
  const chars = Array.from(input);
  let start = 0;
  let end = chars.length;
  while (start < end && whitespace.test(chars[start] ?? '')) start++;
  while (end > start && whitespace.test(chars[end - 1] ?? '')) end--;
  return chars.slice(start, end).join('');
}

/**
 * The API's display-name rule: trimmed, 1 to 40 characters, no control characters.
 * On success `value` is the trimmed name, which is what the API stores.
 */
export function validateDisplayName(input: string): DisplayNameCheck {
  const value = trimLikeRust(input);
  if (value === '') return { ok: false, reason: 'empty' };
  // The API counts code points (Rust chars), not UTF-16 units or graphemes.
  if (Array.from(value).length > DISPLAY_NAME_MAX_LENGTH) return { ok: false, reason: 'too_long' };
  if (controlCharacter.test(value)) return { ok: false, reason: 'control_characters' };
  return { ok: true, value };
}

/**
 * Whether an error from `PATCH /me` means another User already has that name.
 * The API's `conflict` code is shared by several endpoints, so only use this on that call.
 */
export function isDisplayNameTaken(error: unknown): boolean {
  return error instanceof ApiError && error.status === 409 && error.code === 'conflict';
}

/**
 * Why a display name was not saved: a `reason` to show on the field (refused by
 * {@link validateDisplayName}, or `taken` by another User), or any other `error` from the API.
 */
export type DisplayNameRefusal = { reason: DisplayNameProblem | 'taken' } | { error: unknown };

/** What an error from `PATCH /me` means for the display-name step. */
export function displayNameRefusal(error: unknown): DisplayNameRefusal {
  return isDisplayNameTaken(error) ? { reason: 'taken' } : { error };
}

/** A User who has not picked a display name yet must do so before using the app. */
export function isDisplayNameMissing(me: Me): boolean {
  return me.display_name == null;
}

/**
 * The name to show for the signed-in User: their display name, or, until they pick one, their
 * Google name, else their email.
 */
export function nameToShow(me: Me): string {
  return me.display_name ?? me.google_name ?? me.email;
}

export function isAdmin(me: Me): boolean {
  return me.role === 'admin';
}
