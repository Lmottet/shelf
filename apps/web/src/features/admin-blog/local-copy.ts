import type { PostValues } from './post-values';

// Unsaved text kept in this browser (docs/pages/admin-post.md), so that a crash or a lost Session
// loses nothing. It never leaves the browser.

export interface LocalCopy {
  /** When it was last typed. */
  at: number;
  values: PostValues;
}

const keyOf = (id: string) => `hexbound.post-draft.${id}`;

export function keepCopy(id: string, values: PostValues) {
  try {
    localStorage.setItem(keyOf(id), JSON.stringify({ at: Date.now(), values } satisfies LocalCopy));
  } catch {
    // Storage refused (private mode, quota): the page's warning then promises no copy.
  }
}

export function dropCopy(id: string) {
  try {
    localStorage.removeItem(keyOf(id));
  } catch {
    // Nothing was kept there either.
  }
}

/** What an older version of the app, or anything else, left there is not offered. */
export function readCopy(id: string): LocalCopy | null {
  try {
    const copy = JSON.parse(localStorage.getItem(keyOf(id)) ?? 'null') as Partial<LocalCopy> | null;
    const values = copy?.values as Partial<Record<keyof PostValues, unknown>> | undefined;
    const isText = (key: keyof PostValues) => typeof values?.[key] === 'string';
    const isWhole = (['title', 'slug', 'body', 'excerpt', 'language', 'posterAlt'] as const).every((key) => isText(key));
    const isCopy = isWhole && typeof copy?.at === 'number' && Array.isArray(values?.references);
    return isCopy ? (copy as LocalCopy) : null;
  } catch {
    return null;
  }
}
