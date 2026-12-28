import { updateMe } from '@shelf/contract';
import type { Language } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/**
 * Saves the name other Users see, with the language on screen: Me's is only a default until then.
 * `shown` is asked again once saved, for a language switched meanwhile.
 */
export async function saveDisplayName(displayName: string, shown: () => Language) {
  const language = shown();
  const saved = await unwrap(updateMe({ display_name: displayName, language }));
  const now = shown();
  return now === language ? saved : unwrap(updateMe({ language: now }));
}
