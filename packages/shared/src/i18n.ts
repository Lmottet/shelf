import type { Format, ReadingStatus } from '@shelf/contract';

import { ApiError } from './api-error';
import { en } from './locales/en';
import { fr } from './locales/fr';
import type { DisplayNameProblem } from './me';

/**
 * The shared i18next resources, by language then namespace. Each app adds them to its own
 * i18next instance next to its screen namespaces, e.g. `i18n.addResourceBundle('fr', 'errors', resources.fr.errors)`.
 */
export const resources = { fr, en } as const;
export type Language = keyof typeof resources;
export const sharedNamespaces = ['domain', 'errors'] as const;

export function readingStatusLabelKey(status: ReadingStatus) {
  return `domain:readingStatus.${status}` as const;
}

export function formatLabelKey(format: Format) {
  return `domain:format.${format}` as const;
}

// Every `errors` message but the display-name group is a Problem code's.
const { displayName: _, ...codeMessages } = fr.errors;
type ErrorCode = keyof typeof codeMessages;

/**
 * The `errors` key for any thrown value: the Problem's code when there is a message for it,
 * `errors:network` when the API could not be reached, `errors:generic` otherwise.
 */
export function errorMessageKey(error: unknown): `errors:${ErrorCode}` {
  if (!(error instanceof ApiError)) return 'errors:generic';
  if (error.kind === 'network') return 'errors:network';
  const { code } = error;
  return code !== undefined && Object.hasOwn(codeMessages, code) ? `errors:${code as ErrorCode}` : 'errors:generic';
}

/** The message for a display name refused by {@link validateDisplayName}, or taken (see {@link isDisplayNameTaken}). */
export function displayNameMessageKey(problem: DisplayNameProblem | 'taken') {
  return `errors:displayName.${problem}` as const;
}
