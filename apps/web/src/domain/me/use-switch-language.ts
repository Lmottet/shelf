import { useMutation, useQueryClient, type QueryClient } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { updateMe, type Me } from '@shelf/contract';
import { createLanguageSwitch, meKeys, type Language, type LanguageSwitch } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { chooseLanguage } from '@/libs/i18n';

/** One switch per User and query client, so that leaving a page mid-save cannot start a second queue. */
const switches = new WeakMap<QueryClient, Map<string, LanguageSwitch>>();

/**
 * Switches the signed-in User's language: on screen at once, then saved to the User. The error is
 * set when it could not be saved; the previous language is then back on screen.
 */
export function useSwitchLanguage(me: Me) {
  const { i18n } = useTranslation();
  const queryClient = useQueryClient();

  const sessionSwitch = () => {
    const byUser = switches.get(queryClient) ?? new Map<string, LanguageSwitch>();
    switches.set(queryClient, byUser);
    const held = byUser.get(me.id);
    if (held) return held;
    const made = createLanguageSwitch({
      current: () => queryClient.getQueryData(meKeys.detail())?.language ?? me.language,
      show: (language) => {
        const shown = queryClient.getQueryData(meKeys.detail());
        // The Session ended, or someone else signed in: their language is not this switch's to change.
        if (shown?.id !== me.id) return;
        // The guard puts Me's language on screen at each navigation, so it follows.
        queryClient.setQueryData(meKeys.detail(), { ...shown, language });
        chooseLanguage(i18n, language);
      },
      save: (language) => unwrap(updateMe({ language })),
    });
    byUser.set(me.id, made);
    return made;
  };

  // The switch shows and saves the language itself: nothing is read again.
  return useMutation({ meta: { modifies: [] }, mutationFn: (language: Language) => sessionSwitch().switchTo(language) });
}
