import { useId } from 'react';

import { LogOut } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { SessionInfo } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { useRevokeSession, useSessions } from '@/domain/me/queries';
import { shownLanguage } from '@/libs/i18n';
import { useSignOut, useSignOutEverywhere } from '@/libs/session/use-sign-out';
import { formatInstantDay } from '@/utils/format';

/** This one first, then the most recently used. */
const inOrder = (sessions: readonly SessionInfo[]) =>
  sessions.toSorted((a, b) => Number(b.current) - Number(a.current) || Date.parse(b.last_used_at) - Date.parse(a.last_used_at));

/** The devices signed in, each with its sign-out, then all of them at once. It loads and fails on its own. */
export function SessionsSection() {
  const { t } = useTranslation('profile');
  const headingId = useId();
  return (
    <section aria-labelledby={headingId} className='flex flex-col items-start gap-3'>
      <h2 id={headingId} className='font-serif text-2xl font-semibold tracking-tight'>
        {t('sessions')}
      </h2>
      <SessionList />
    </section>
  );
}

function SessionList() {
  const sessions = useSessions();
  const { t } = useTranslation(['profile', 'errors']);
  const everywhere = useSignOutEverywhere();

  return (
    <>
      <Devices sessions={sessions} />
      {/* Offered even when the list cannot be read. */}
      <Button
        variant='outline'
        className='max-sm:h-11'
        disabled={everywhere.isPending}
        onClick={() => {
          everywhere.mutate();
        }}
      >
        <LogOut aria-hidden />
        {t('signOutEverywhere')}
      </Button>
      {everywhere.error === null ? null : <ErrorAlert>{t(errorMessageKey(everywhere.error))}</ErrorAlert>}
    </>
  );
}

function Devices({ sessions }: Readonly<{ sessions: ReturnType<typeof useSessions> }>) {
  if (sessions.data === undefined) {
    return sessions.error === null ? <Loading /> : <LoadFailure error={sessions.error} onRetry={() => void sessions.refetch()} />;
  }
  return (
    <ul className='w-full divide-y'>
      {inOrder(sessions.data).map((session) => (
        <SessionRow key={session.id} session={session} />
      ))}
    </ul>
  );
}

/** One Session. This one signs out as the header does; another is revoked and leaves the list. */
function SessionRow({ session }: Readonly<{ session: SessionInfo }>) {
  const { t, i18n } = useTranslation(['profile', 'errors']);
  const signOut = useSignOut();
  const revoke = useRevokeSession();
  const action = session.current ? signOut : revoke;
  const detailsId = useId();
  const language = shownLanguage(i18n);
  const kind = t(`kind.${session.kind}`);

  return (
    <li className='flex flex-col gap-2 py-3 first:pt-0'>
      <div className='flex items-start justify-between gap-3'>
        <div id={detailsId} className='min-w-0'>
          <p className='font-medium'>{session.current ? t('thisOne', { kind }) : kind}</p>
          <p className='text-sm text-muted-foreground'>{t('lastUsed', { date: formatInstantDay(session.last_used_at, language) })}</p>
          <p className='text-sm text-muted-foreground'>{t('since', { date: formatInstantDay(session.created_at, language) })}</p>
        </div>
        <Button
          variant='outline'
          size='sm'
          className='max-sm:h-11'
          aria-describedby={detailsId}
          disabled={action.isPending}
          onClick={() => {
            if (session.current) signOut.mutate();
            else revoke.mutate(session.id);
          }}
        >
          {t('signOut')}
        </Button>
      </div>
      {action.error === null ? null : <ErrorAlert>{t(errorMessageKey(action.error))}</ErrorAlert>}
    </li>
  );
}
