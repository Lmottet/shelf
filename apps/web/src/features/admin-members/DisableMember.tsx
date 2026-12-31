import { useTranslation } from 'react-i18next';

import type { UserSummary } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { useSetMemberDisabled } from '@/domain/member/queries';

/** One press either way: nothing is lost. The one button stays, so the focus does too. */
export function DisableMember({ user, name }: Readonly<{ user: UserSummary; name: string }>) {
  const { t } = useTranslation(['adminMembers', 'errors']);
  const set = useSetMemberDisabled();
  const action = user.disabled ? 'enable' : 'disable';

  return (
    <>
      <Button
        variant='outline'
        size='sm'
        isTouchSized
        aria-label={t(`${action}.named`, { name })}
        onClick={() => {
          if (!set.isPending) set.mutate({ id: user.id, disabled: !user.disabled });
        }}
      >
        {t(`${action}.action`)}
      </Button>
      {set.error ? <ErrorAlert>{t(errorMessageKey(set.error))}</ErrorAlert> : null}
    </>
  );
}
