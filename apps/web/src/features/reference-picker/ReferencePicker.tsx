import { useEffect, useId, useRef, useState } from 'react';

import { Link } from '@tanstack/react-router';

import { ArrowDown, ArrowUp, ExternalLink, LibraryBig, UserRound, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Button } from '@/components/ui/button';
import { Cover } from '@/components/ui/cover';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useAuthorSearch } from '@/domain/author/queries';
import { useEditionSearch } from '@/domain/edition/queries';
import { useSeriesSearch } from '@/domain/series/queries';
import { useDebounced } from '@/hooks/use-debounced';
import { useLanguage } from '@/libs/i18n';
import { languageName } from '@/utils/format';

import { chosenAuthor, chosenBook, chosenSeries, type ChosenReference } from './chosen';

/** So many of each, so that the Series and authors are not pushed off the screen by the books. */
const SHOWN = 6;

const result = 'flex w-full items-center gap-3 p-2.5 text-left focus-ring hover:bg-accent focus-visible:ring-inset';

function Mark({ reference }: Readonly<{ reference: ChosenReference }>) {
  return (
    <span aria-hidden className='flex w-10 shrink-0 justify-center'>
      {reference.kind === 'edition' ? <Cover size='xs' title={reference.name} src={reference.coverUrl} seed={reference.id} /> : null}
      {reference.kind === 'series' ? <LibraryBig className='size-5 text-muted-foreground' /> : null}
      {reference.kind === 'author' ? <UserRound className='size-5 text-muted-foreground' /> : null}
    </span>
  );
}

function Named({
  reference,
  onPick,
}: Readonly<{ reference: Exclude<ChosenReference, { kind: 'edition' }>; onPick: (reference: ChosenReference) => void }>) {
  const { t } = useTranslation('referencePicker');
  return (
    <li>
      <button
        type='button'
        className={result}
        onClick={() => {
          onPick(reference);
        }}
      >
        <Mark reference={reference} />
        <span className='flex min-w-0 flex-col wrap-anywhere'>
          <span className='font-serif font-semibold'>{reference.name}</span>
          <span className='text-xs text-muted-foreground'>{t(reference.kind)}</span>
        </span>
      </button>
    </li>
  );
}

interface ResultsProps {
  text: string;
  withAuthors: boolean;
  taken: ReadonlySet<string>;
  onPick: (reference: ChosenReference) => void;
}

/** Whether a search found more than is shown of it. */
function hasMore(searches: readonly (readonly { id: string }[])[], taken: ReadonlySet<string>) {
  return searches.some((found) => found.filter((one) => !taken.has(one.id)).length > SHOWN);
}

function Results({ text, withAuthors, taken, onPick }: Readonly<ResultsProps>) {
  const { t } = useTranslation(['referencePicker', 'domain']);
  const language = useLanguage();
  // Read again on return from the tab that adds a book, however fresh.
  const editions = useEditionSearch(text, { isReadOnReturn: true });
  const series = useSeriesSearch(text);
  const authorSearch = useAuthorSearch(withAuthors ? text : '');
  const failed = [editions, series, authorSearch].find((query) => query.isLoadingError);
  if (failed)
    return (
      <LoadFailure
        error={failed.error}
        onRetry={() => void Promise.all([editions.refetch(), series.refetch(), ...(withAuthors ? [authorSearch.refetch()] : [])])}
      />
    );
  if (editions.data === undefined || series.data === undefined || (withAuthors && authorSearch.data === undefined)) return <Loading />;

  const books = editions.data.editions.filter((edition) => !taken.has(edition.id)).slice(0, SHOWN);
  const named = [
    ...series.data
      .filter((one) => !taken.has(one.id))
      .slice(0, SHOWN)
      .map((one) => chosenSeries(one)),
    ...(authorSearch.data ?? [])
      .filter((one) => !taken.has(one.id))
      .slice(0, SHOWN)
      .map((one) => chosenAuthor(one)),
  ];
  if (books.length === 0 && named.length === 0) {
    return (
      <p role='status' className='text-sm'>
        {t('none')}
      </p>
    );
  }
  return (
    <>
      <ul aria-label={t('results')} className='flex flex-col divide-y rounded-lg border bg-card'>
        {books.map((edition) => {
          const reference = chosenBook(edition);
          const facts = [
            edition.publication_year,
            edition.language ? languageName(edition.language, language) : null,
            t(`domain:format.${edition.format}`),
          ].filter((fact) => fact != null);
          return (
            <li key={edition.id}>
              <button
                type='button'
                className={result}
                onClick={() => {
                  onPick(reference);
                }}
              >
                <Mark reference={reference} />
                <span className='flex min-w-0 flex-col wrap-anywhere'>
                  <span className='font-serif font-semibold'>{edition.title}</span>
                  {reference.authors ? <span className='text-sm'>{reference.authors}</span> : null}
                  <span className='tabular text-xs text-muted-foreground'>{facts.join(' · ')}</span>
                </span>
              </button>
            </li>
          );
        })}
        {named.map((reference) => (
          <Named key={reference.id} reference={reference} onPick={onPick} />
        ))}
      </ul>
      {hasMore([editions.data.editions, series.data, authorSearch.data ?? []], taken) ? (
        <p className='text-sm text-muted-foreground'>{t('more')}</p>
      ) : null}
    </>
  );
}

interface ReferencePickerProps<Reference extends ChosenReference> {
  label: string;
  value: readonly Reference[];
  onChange: (value: Reference[]) => void;
  max: number;
  /** Authors are found too: `Reference` must then take them. */
  withAuthors?: boolean;
}

/** Books and Series, and Authors where asked, searched for and put in order. */
export function ReferencePicker<Reference extends ChosenReference>({
  label,
  value: references,
  onChange,
  max,
  withAuthors = false,
}: Readonly<ReferencePickerProps<Reference>>) {
  const { t } = useTranslation('referencePicker');
  const id = useId();
  const [typed, setTyped] = useState('');
  const settled = useDebounced(typed.trim());
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLOListElement>(null);
  const refocusRef = useRef<string>(null);
  const isFull = references.length >= max;
  const hint = withAuthors ? 'hintAll' : 'hint';

  // A row moved takes its buttons with it, which drops the focus.
  useEffect(() => {
    if (!refocusRef.current) return;
    listRef.current?.querySelector<HTMLElement>(`[data-move="${CSS.escape(refocusRef.current)}"]`)?.focus();
    refocusRef.current = null;
  }, [references]);

  const move = (from: number, by: -1 | 1) => {
    const next = [...references];
    const [moved] = next.splice(from, 1);
    if (!moved || from + by < 0 || from + by > next.length) return;
    next.splice(from + by, 0, moved);
    refocusRef.current = `${moved.id}:${by}`;
    onChange(next);
  };

  return (
    <div className='flex flex-col gap-2'>
      <Label htmlFor={id}>{label}</Label>
      {references.length > 0 ? (
        <ol ref={listRef} aria-label={t(withAuthors ? 'chosenAll' : 'chosen')} className='flex flex-col divide-y border-y'>
          {references.map((reference, index) => (
            <li key={reference.id} className='flex items-center gap-3 py-2'>
              <span className='tabular w-5 shrink-0 text-right text-sm text-muted-foreground'>{index + 1}</span>
              <Mark reference={reference} />
              <span className='flex min-w-0 flex-1 flex-col wrap-anywhere'>
                <span className='font-serif font-semibold'>{reference.name}</span>
                <span className='text-sm text-muted-foreground'>{reference.kind === 'edition' ? reference.authors : t(reference.kind)}</span>
              </span>
              <span className='flex shrink-0'>
                {([-1, 1] as const).map((by) => (
                  <Button
                    key={by}
                    type='button'
                    variant='ghost'
                    size='icon-sm'
                    className='aria-disabled:opacity-40 max-sm:size-11'
                    data-move={`${reference.id}:${by}`}
                    aria-label={t(by === -1 ? 'up' : 'down', { name: reference.name })}
                    // Not `disabled`, which would drop the focus of one that reached the end.
                    aria-disabled={index + by < 0 || index + by >= references.length}
                    onClick={() => {
                      move(index, by);
                    }}
                  >
                    {by === -1 ? <ArrowUp aria-hidden /> : <ArrowDown aria-hidden />}
                  </Button>
                ))}
                <Button
                  type='button'
                  variant='ghost'
                  size='icon-sm'
                  className='max-sm:size-11'
                  aria-label={t('remove', { name: reference.name })}
                  onClick={() => {
                    onChange(references.filter((other) => other.id !== reference.id));
                    inputRef.current?.focus();
                  }}
                >
                  <X aria-hidden />
                </Button>
              </span>
            </li>
          ))}
        </ol>
      ) : null}
      <Input
        ref={inputRef}
        id={id}
        type='search'
        autoComplete='off'
        aria-describedby={`${id}-hint`}
        readOnly={isFull}
        value={typed}
        onChange={(event) => {
          setTyped(event.target.value);
        }}
        onKeyDown={(event) => {
          // Enter in a search field must not save the form around it.
          if (event.key === 'Enter') event.preventDefault();
        }}
      />
      <p id={`${id}-hint`} className='text-xs text-muted-foreground'>
        {t(isFull ? 'full' : hint, { max })}
      </p>
      {!isFull && settled && typed.trim() ? (
        <Results
          text={settled}
          withAuthors={withAuthors}
          taken={new Set(references.map((reference) => reference.id))}
          onPick={(reference) => {
            // Without `withAuthors` no author is offered, so what is picked is a `Reference`.
            onChange([...references, reference as Reference]);
            setTyped('');
            inputRef.current?.focus();
          }}
        />
      ) : null}
      {/* In a new tab, so that what is typed here stays. */}
      <Link
        to='/library/add'
        target='_blank'
        className='inline-flex items-center gap-1.5 self-start rounded-sm text-sm text-primary focus-ring hover:underline max-sm:py-3'
      >
        {t('add')}
        <ExternalLink aria-hidden className='size-3.5' />
      </Link>
    </div>
  );
}
