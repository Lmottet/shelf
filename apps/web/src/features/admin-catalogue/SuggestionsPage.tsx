import { useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { AcceptSuggestion, TagSuggestion } from '@shelf/contract/model';
import { ApiError, errorMessageKey } from '@shelf/shared';

import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Loaded } from '@/components/feedback/Loaded';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Button } from '@/components/ui/button';
import { useUsers } from '@/domain/member/queries';
import { useAcceptSuggestion, usePendingSuggestions, useRejectSuggestion } from '@/domain/tag/queries';
import { useDialogSubject } from '@/hooks/use-dialog-subject';
import { useOpener } from '@/hooks/use-opener';
import { useLanguage } from '@/libs/i18n';
import { formatInstantDay } from '@/utils/format';

import { newTag, TagDialog, TagForm } from './TagDialog';

/** The other Admin decided it first, or it is gone. */
const isDecided = (error: unknown) => error instanceof ApiError && (error.code === 'already_decided' || error.code === 'not_found');

function Acceptance({ suggestion, onAccepted, onDecided }: Readonly<{ suggestion: TagSuggestion; onAccepted: () => void; onDecided: () => void }>) {
  const { t } = useTranslation('adminCatalogue');
  const accept = useAcceptSuggestion();

  // Not `mutate`’s callbacks: they are dropped if the dialog was closed meanwhile.
  const send = async (tag: AcceptSuggestion) => {
    try {
      await accept.mutateAsync({ id: suggestion.id, tag });
      onAccepted();
    } catch (error) {
      // Any other failure is shown by the form.
      if (isDecided(error)) onDecided();
    }
  };

  return (
    <TagForm
      initial={newTag(suggestion.name)}
      submit={t('suggestion.accept')}
      taken='suggestion.taken'
      isPending={accept.isPending}
      error={isDecided(accept.error) ? null : accept.error}
      onSubmit={(tag) => void send(tag)}
    />
  );
}

interface RowProps {
  suggestion: TagSuggestion;
  /** Who asked, once it is known. */
  asker: string | undefined;
  onAccept: (opener: HTMLElement) => void;
  onReject: () => void;
  onRejected: () => void;
  onDecided: () => void;
}

function Row({ suggestion, asker, onAccept, onReject, onRejected, onDecided }: Readonly<RowProps>) {
  const { t } = useTranslation(['adminCatalogue', 'errors']);
  const language = useLanguage();
  const reject = useRejectSuggestion();
  const { name, note } = suggestion;
  const date = formatInstantDay(suggestion.created_at, language);

  // Not `mutate`’s callbacks: the row is gone by the time a refusal is told.
  const turnDown = async () => {
    onReject();
    try {
      await reject.mutateAsync(suggestion.id);
      onRejected();
    } catch (error) {
      // Any other failure is shown under the row.
      if (isDecided(error)) onDecided();
    }
  };

  return (
    <li className='flex flex-col gap-2 py-4'>
      <div className='flex flex-wrap items-start gap-x-4 gap-y-2'>
        <div className='flex min-w-0 flex-1 basis-60 flex-col gap-1'>
          <p className='font-medium wrap-anywhere'>{name}</p>
          {note ? <p className='max-w-prose text-sm wrap-anywhere whitespace-pre-line'>{note}</p> : null}
          <p className='text-sm wrap-anywhere text-muted-foreground'>{asker === undefined ? date : t('suggestion.asked', { name: asker, date })}</p>
        </div>
        <div className='flex gap-2'>
          <Button
            variant='outline'
            size='sm'
            className='max-sm:h-11'
            aria-label={t('suggestion.acceptNamed', { name })}
            disabled={reject.isPending}
            onClick={(event) => {
              reject.reset();
              onAccept(event.currentTarget);
            }}
          >
            {t('suggestion.accept')}
          </Button>
          <Button
            variant='ghost'
            size='sm'
            className='max-sm:h-11'
            aria-label={t('suggestion.rejectNamed', { name })}
            disabled={reject.isPending}
            onClick={() => void turnDown()}
          >
            {t('suggestion.reject')}
          </Button>
        </div>
      </div>
      {reject.error && !isDecided(reject.error) ? <ErrorAlert>{t(errorMessageKey(reject.error))}</ErrorAlert> : null}
    </li>
  );
}

/** The Tags members ask for, oldest first. */
export function SuggestionsPage() {
  const { t } = useTranslation('adminCatalogue');
  const suggestions = usePendingSuggestions();
  const users = useUsers(Boolean(suggestions.data?.length));
  const accepting = useDialogSubject<TagSuggestion>();
  // The one the other Admin got to first: said here, as its row leaves the list.
  const [decided, setDecided] = useState<string | null>(null);
  const { fallbackRef, remember, returnFocus, leaveRow } = useOpener<HTMLDivElement>();

  const askerOf = (id: string) => {
    const user = users.data?.find((one) => one.id === id);
    return user ? (user.display_name ?? user.email) : undefined;
  };

  return (
    <div ref={fallbackRef} tabIndex={-1} className='flex w-full max-w-2xl min-w-0 flex-col gap-4 focus:outline-none'>
      {decided === null ? null : <ErrorAlert>{t('suggestion.decided', { name: decided })}</ErrorAlert>}
      <Loaded query={suggestions}>
        {(pending) =>
          pending.length === 0 ? (
            <EmptyState message={t('suggestion.none')} />
          ) : (
            <>
              {users.isLoadingError ? (
                <LoadFailure error={users.error} message={t('suggestion.noNames')} onRetry={() => void users.refetch()} />
              ) : null}
              <ul className='flex flex-col divide-y'>
                {pending.map((suggestion) => (
                  <Row
                    key={suggestion.id}
                    suggestion={suggestion}
                    asker={askerOf(suggestion.suggested_by)}
                    onAccept={(opener) => {
                      remember(opener);
                      setDecided(null);
                      accepting.open(suggestion);
                    }}
                    onReject={() => {
                      setDecided(null);
                    }}
                    onRejected={leaveRow}
                    onDecided={() => {
                      leaveRow();
                      setDecided(suggestion.name);
                    }}
                  />
                ))}
              </ul>
            </>
          )
        }
      </Loaded>
      <TagDialog
        isOpen={accepting.isOpen}
        title={t('suggestion.title')}
        onClose={() => {
          accepting.close();
        }}
        returnFocus={returnFocus}
      >
        {accepting.subject ? (
          <Acceptance
            key={accepting.opening}
            suggestion={accepting.subject}
            onAccepted={() => {
              accepting.close(accepting.opening);
            }}
            onDecided={() => {
              setDecided(accepting.subject?.name ?? null);
              accepting.close(accepting.opening);
            }}
          />
        ) : null}
      </TagDialog>
    </div>
  );
}
