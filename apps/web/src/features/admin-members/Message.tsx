import { useState } from 'react';

import { useTranslation } from 'react-i18next';

/** The message that invites `email`, in your own language: Hexbound sends none itself. */
export function useInvitationMessage(email: string) {
  const { t } = useTranslation('adminMembers');
  return t('message.text', { url: `${globalThis.location.origin}/login`, email });
}

/** The message to a member whose email was changed to `email`. */
export function useNewSignInMessage(email: string) {
  const { t } = useTranslation('adminMembers');
  return t('message.signInText', { url: `${globalThis.location.origin}/login`, email });
}

/** Copies a text, and keeps how it went. */
export function useCopy(text: string) {
  const [outcome, setOutcome] = useState<'copied' | 'failed' | null>(null);
  return {
    outcome,
    copy: async () => {
      // Emptied first, so that a second copy is announced again.
      setOutcome(null);
      try {
        await navigator.clipboard.writeText(text);
        setOutcome('copied');
      } catch {
        setOutcome('failed');
      }
    },
  };
}

export function MessageText({ children }: Readonly<{ children: string }>) {
  return <p className='rounded-lg bg-muted p-3 text-left text-sm wrap-anywhere select-all'>{children}</p>;
}

/** Always there, so that what it then says is announced. */
export function CopyOutcome({ outcome }: Readonly<{ outcome: 'copied' | 'failed' | null }>) {
  const { t } = useTranslation('adminMembers');
  return (
    <p role='status' className='text-sm text-muted-foreground empty:sr-only'>
      {outcome ? t(`message.${outcome}`) : null}
    </p>
  );
}
