import { useRef, useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { UserSummary } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useSetMemberDisabled } from '@/domain/member/queries';

/** Disables after asking; enables in one press. The one button stays, so the focus does too. */
export function DisableMember({ user, name }: Readonly<{ user: UserSummary; name: string }>) {
  const { t } = useTranslation(['adminMembers', 'errors']);
  const set = useSetMemberDisabled();
  const [isAsking, setIsAsking] = useState(false);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const action = user.disabled ? 'enable' : 'disable';

  return (
    <>
      <Button
        ref={buttonRef}
        variant='outline'
        size='sm'
        isTouchSized
        aria-label={t(`${action}.named`, { name })}
        onClick={() => {
          if (set.isPending) return;
          if (user.disabled) set.mutate({ id: user.id, disabled: false });
          else setIsAsking(true);
        }}
      >
        {t(`${action}.action`)}
      </Button>
      <ConfirmDialog
        isOpen={isAsking}
        onOpenChange={setIsAsking}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          buttonRef.current?.focus();
        }}
        title={t('disable.title', { name })}
        description={t('disable.description')}
        cancel={t('cancel')}
        confirm={t('disable.action')}
        onConfirm={() => {
          set.mutate({ id: user.id, disabled: true });
        }}
      />
      {set.error ? <ErrorAlert>{t(errorMessageKey(set.error))}</ErrorAlert> : null}
    </>
  );
}
