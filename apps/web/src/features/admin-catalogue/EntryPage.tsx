import { useId, useRef, useState, type ComponentType, type ReactNode, type SubmitEvent } from 'react';

import type { UseMutationResult } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';
import { errorMessageKey, LIMITS } from '@shelf/shared';

import { BackLink } from '@/capabilities/navigation/BackLink';
import { UnsavedChangesGuard } from '@/capabilities/unsaved-changes/UnsavedChangesGuard';
import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { PageTitle } from '@/components/layout/PageTitle';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useDebounced } from '@/hooks/use-debounced';

import { matchesOf, type Kind, type Named } from './Matches';

/** An Author or a Series as its page reads it: the name, and every book it holds. */
export interface Entry extends Named {
  editions: readonly Edition[];
}

/** Reads the one chosen to stay, to show its books before the two are merged. */
export type ReadTarget = ComponentType<{ id: string; children: (target: Entry, books: ReactNode) => ReactNode }>;

/** The rename, merge and deletion of one Author or Series. */
export interface Changes {
  rename: UseMutationResult<Named, Error, string>;
  merge: UseMutationResult<unknown, Error, string>;
  remove: UseMutationResult<void, Error, void>;
}

function NameForm({ name, rename, isLeaving }: Readonly<{ name: string; rename: Changes['rename']; isLeaving: () => boolean }>) {
  const { t } = useTranslation(['adminCatalogue', 'errors']);
  const id = useId();
  // Nothing typed: the field follows the saved name.
  const [typed, setTyped] = useState<string | null>(null);
  const [isMissing, setIsMissing] = useState(false);
  const isUnsaved = typed !== null && typed.trim() !== name;
  const refusal = rename.error ? t(errorMessageKey(rename.error)) : null;
  const message = isMissing ? t('nameRequired') : refusal;

  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    const next = (typed ?? name).trim();
    if (next === '') {
      setIsMissing(true);
    } else if (next === name) {
      setTyped(null);
    } else if (!rename.isPending) {
      rename.mutate(next, {
        onSuccess: () => {
          // What was typed since stays.
          setTyped((current) => (current?.trim() === next ? null : current));
        },
      });
    }
  };

  return (
    <form noValidate onSubmit={submit} className='flex flex-col gap-1.5'>
      <UnsavedChangesGuard unsaved={() => isUnsaved && !isLeaving()} />
      <Label htmlFor={id}>{t('name')}</Label>
      <div className='flex flex-wrap gap-2'>
        <Input
          id={id}
          autoComplete='off'
          maxLength={LIMITS.name}
          aria-invalid={message !== null}
          aria-describedby={message === null ? undefined : `${id}-error`}
          className='min-w-0 flex-1 basis-60'
          isTouchSized
          value={typed ?? name}
          onChange={(event) => {
            setTyped(event.target.value);
            setIsMissing(false);
            rename.reset();
          }}
        />
        <Button type='submit' isTouchSized disabled={(typed ?? name) === name || rename.isPending}>
          {t('save')}
        </Button>
      </div>
      {message === null ? null : (
        <p id={`${id}-error`} role='alert' className='text-sm text-destructive'>
          {message}
        </p>
      )}
    </form>
  );
}

interface MergeProps {
  kind: Kind;
  entry: Entry;
  merge: Changes['merge'];
  Target: ReadTarget;
  isBusy: boolean;
  onConfirm: (into: string) => void;
  onClose: () => void;
}

function Confirm({
  kind,
  entry,
  target,
  isBusy,
  onConfirm,
}: Readonly<Pick<MergeProps, 'kind' | 'entry' | 'isBusy' | 'onConfirm'> & { target: Entry }>) {
  const { t } = useTranslation('adminCatalogue');
  const held = new Set(target.editions.map((edition) => edition.id));
  const moving = entry.editions.filter((edition) => !held.has(edition.id)).length;
  const already = entry.editions.length - moving;
  const names = { name: entry.name, into: target.name };
  return (
    <ConfirmDialog
      trigger={
        <Button variant='outline' isTouchSized disabled={isBusy}>
          {t(`${kind}.merge.submit`)}
        </Button>
      }
      title={t(`${kind}.merge.confirmTitle`, names)}
      description={[
        t(`${kind}.merge.confirmWarning`, names),
        t('moving', { count: moving }),
        already > 0 ? t(`${kind}.merge.already`, { ...names, count: already }) : null,
      ]
        .filter((sentence) => sentence !== null)
        .join(' ')}
      cancel={t(`${kind}.merge.keep`)}
      confirm={t(`${kind}.merge.submit`)}
      onConfirm={() => {
        onConfirm(target.id);
      }}
    />
  );
}

/** One function for good: an inline one would take the focus back at every render. */
const focusOnArrival = (node: HTMLElement | null) => node?.focus();

/** The merge, in place: find the one that stays, look at its books, confirm. */
function Merge({ kind, entry, merge, Target, isBusy, onConfirm, onClose }: Readonly<MergeProps>) {
  const { t } = useTranslation(['adminCatalogue', 'errors']);
  const titleId = useId();
  const [typed, setTyped] = useState('');
  const [into, setInto] = useState<string | null>(null);
  const text = typed.trim();
  const asked = useDebounced(text);
  const Matches = matchesOf[kind];

  return (
    <section aria-labelledby={titleId} className='flex flex-col gap-4'>
      <div className='flex flex-col gap-1'>
        <h2 id={titleId} className='font-serif text-2xl font-semibold tracking-tight'>
          {t(`${kind}.merge.title`)}
        </h2>
        <p className='text-sm text-muted-foreground'>{t(`${kind}.merge.hint`)}</p>
      </div>
      {into === null ? (
        <>
          <Input
            type='search'
            autoFocus
            autoComplete='off'
            aria-label={t(`${kind}.merge.search`)}
            placeholder={t(`${kind}.merge.search`)}
            isTouchSized
            value={typed}
            onChange={(event) => {
              setTyped(event.target.value);
              merge.reset();
            }}
          />
          {text && asked ? (
            <Matches text={asked} without={entry.id}>
              {(match) => (
                <button
                  type='button'
                  className='block w-full py-2.5 text-left font-medium wrap-anywhere text-primary focus-ring hover:underline focus-visible:ring-inset max-sm:py-3'
                  onClick={() => {
                    setInto(match.id);
                  }}
                >
                  {match.name}
                </button>
              )}
            </Matches>
          ) : null}
          <Button variant='ghost' className='self-start' isTouchSized onClick={onClose}>
            {t('cancel')}
          </Button>
        </>
      ) : (
        <>
          <Target id={into}>
            {(target, books) => (
              <>
                {/* Takes the focus of the match that was pressed, which is gone. */}
                <h3 ref={focusOnArrival} tabIndex={-1} className='rounded-sm text-lg font-semibold wrap-anywhere focus-ring'>
                  {target.name}
                </h3>
                {target.editions.length === 0 ? <p>{t('noBooks')}</p> : books}
                {merge.error ? <ErrorAlert>{t(errorMessageKey(merge.error))}</ErrorAlert> : null}
                <div>
                  <Confirm kind={kind} entry={entry} target={target} isBusy={isBusy} onConfirm={onConfirm} />
                </div>
              </>
            )}
          </Target>
          <div className='flex flex-wrap gap-3'>
            <Button
              variant='ghost'
              isTouchSized
              disabled={isBusy}
              onClick={() => {
                merge.reset();
                setInto(null);
              }}
            >
              {t(`${kind}.merge.other`)}
            </Button>
            <Button variant='ghost' isTouchSized disabled={isBusy} onClick={onClose}>
              {t('cancel')}
            </Button>
          </div>
        </>
      )}
    </section>
  );
}

interface EntryPageProps {
  kind: Kind;
  entry: Entry;
  books: ReactNode;
  changes: Changes;
  isLeaving: () => boolean;
  Target: ReadTarget;
  /** Why it cannot be deleted as it stands, if it cannot. */
  kept?: string;
}

/** One Author or Series: its name, its books, and the two ways to be rid of it. */
export function EntryPage({ kind, entry, books, changes, isLeaving, Target, kept }: Readonly<EntryPageProps>) {
  const { t } = useTranslation(['adminCatalogue', 'errors']);
  const booksId = useId();
  const careId = useId();
  const [isMerging, setIsMerging] = useState(false);
  // The button is gone while the merge is open: it takes the focus back when it is there again.
  const wasMergingRef = useRef(false);
  const { rename, merge, remove } = changes;
  const isBusy = merge.isPending || merge.isSuccess || remove.isPending || remove.isSuccess;

  return (
    <div className='flex w-full max-w-2xl min-w-0 flex-col gap-8'>
      <div className='flex flex-col gap-4'>
        <BackLink to={kind === 'author' ? 'adminAuthors' : 'adminSeries'} />
        <PageTitle>{entry.name}</PageTitle>
      </div>
      <NameForm name={entry.name} rename={rename} isLeaving={isLeaving} />
      <section aria-labelledby={booksId} className='flex flex-col gap-2'>
        <h2 id={booksId} className='font-serif text-2xl font-semibold tracking-tight'>
          {t('books')}
        </h2>
        {entry.editions.length === 0 ? <p>{t('noBooks')}</p> : books}
      </section>
      <div className='border-t pt-5'>
        {isMerging ? (
          <Merge
            kind={kind}
            entry={entry}
            merge={merge}
            Target={Target}
            isBusy={isBusy}
            onConfirm={(into) => {
              merge.mutate(into);
            }}
            onClose={() => {
              merge.reset();
              setIsMerging(false);
            }}
          />
        ) : (
          <section aria-labelledby={careId} className='flex flex-col items-start gap-3'>
            <h2 id={careId} className='sr-only'>
              {t('careTitle')}
            </h2>
            {remove.error ? <ErrorAlert>{t(errorMessageKey(remove.error))}</ErrorAlert> : null}
            {/* A refusal has just said it. */}
            {kept && !remove.error ? <p className='max-w-prose text-sm text-muted-foreground'>{kept}</p> : null}
            <div className='flex flex-wrap gap-3'>
              <Button
                ref={(node) => {
                  if (!node || !wasMergingRef.current) return;
                  wasMergingRef.current = false;
                  node.focus();
                }}
                variant='outline'
                isTouchSized
                disabled={isBusy}
                onClick={() => {
                  wasMergingRef.current = true;
                  remove.reset();
                  setIsMerging(true);
                }}
              >
                {t(`${kind}.merge.action`)}
              </Button>
              {kept ? null : (
                <ConfirmDialog
                  trigger={
                    <Button variant='outline' isTouchSized disabled={isBusy}>
                      {t(`${kind}.delete.action`)}
                    </Button>
                  }
                  title={t(`${kind}.delete.title`, { name: entry.name })}
                  description={t(`${kind}.delete.warning`)}
                  cancel={t(`${kind}.delete.keep`)}
                  confirm={t(`${kind}.delete.confirm`)}
                  onConfirm={() => {
                    remove.mutate();
                  }}
                />
              )}
            </div>
          </section>
        )}
      </div>
    </div>
  );
}
