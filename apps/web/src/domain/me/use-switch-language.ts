import { useState } from 'react';

import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useRouteContext } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { updateMe } from '@shelf/contract';
import { createLanguageSwitch, meKeys, type Language } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import { chooseLanguage } from '@/libs/i18n';

/**
 * Switches the signed-in User's language: on screen at once, then saved to the User. The error is
 * set when it could not be saved; the previous language is then back on screen.
 */
export function useSwitchLanguage() {
  const { i18n } = useTranslation();
  const queryClient = useQueryClient();
  const { me } = useRouteContext({ from: '/_authenticated' });

  const [languageSwitch] = useState(() =>
    createLanguageSwitch({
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
    }),
  );

  return useMutation({ mutationFn: (language: Language) => languageSwitch.switchTo(language) });
}
