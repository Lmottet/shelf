import { useId, useState, type SubmitEvent } from 'react';

import { Check, Plus, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, Tag } from '@shelf/contract/model';
import { LIMITS } from '@shelf/shared';

import { useDirty } from '@/capabilities/unsaved-changes/Dirty';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import { useToggleTag, useUnsavedTags } from '@/domain/library-item/record';
import { useOwnSuggestions, useSuggestTag, useTags } from '@/domain/tag/queries';
import { cn } from '@/utils/cn';
import { fold } from '@/utils/fold';

import { bare, Failure, field, filled, Section, touch, useEditing } from './Parts';

/** A Tag with its own colour beside its name. */
export function TagPill({ tag, children }: Readonly<{ tag: Tag; children?: React.ReactNode }>) {
  return (
    <Badge className='gap-1.5 text-left whitespace-normal'>
      {/* The colour is the Tag's own, given by an Admin: data, not a token. */}
      <span aria-hidden className='size-2 shrink-0 rounded-full' style={{ backgroundColor: tag.color }} />
      {tag.name}
      {children}
    </Badge>
  );
}

/** A list of Tags; Moods are named, so that they read as apart. */
export function TagList({ label, isNamed = false, children }: Readonly<{ label: string; isNamed?: boolean; children: React.ReactNode }>) {
  return (
    <div className='flex flex-col gap-1.5'>
      {isNamed ? (
        <p aria-hidden className='text-xs font-medium text-muted-foreground'>
          {label}
        </p>
      ) : null}
      <ul aria-label={label} className='flex flex-wrap items-center gap-1.5'>
        {children}
      </ul>
    </div>
  );
}

function Suggest({ name }: Readonly<{ name: string }>) {
  const { t } = useTranslation('book');
  const id = useId();
  const suggest = useSuggestTag();
  const [note, setNote] = useState('');
  useDirty(note !== '');

  if (suggest.isSuccess && suggest.variables.name === name) return <p role='status'>{t('suggested')}</p>;
  const submit = (event: SubmitEvent) => {
    event.preventDefault();
    suggest.mutate(
      { name, ...(note.trim() && { note: note.trim() }) },
      {
        onSuccess: () => {
          setNote('');
        },
      },
    );
  };
  return (
    <form onSubmit={submit} className='flex flex-col items-start gap-2'>
      <Label htmlFor={id}>{t('suggestNote')}</Label>
      <Textarea
        id={id}
        maxLength={LIMITS.tagNote}
        className='min-h-16'
        value={note}
        onChange={(event) => {
          setNote(event.target.value);
        }}
      />
      <Button type='submit' variant='outline' className={field} disabled={suggest.isPending}>
        {t('suggest', { name })}
      </Button>
      <Failure error={suggest.error} />
    </form>
  );
}

/** Your pending and rejected suggestions: the only place their outcome shows. */
function Suggestions() {
  const { t } = useTranslation('book');
  const mine = useOwnSuggestions();
  const shown = (mine.data ?? []).filter((suggestion) => suggestion.status !== 'accepted');
  if (mine.isLoadingError) return <LoadFailure error={mine.error} onRetry={() => void mine.refetch()} />;
  if (shown.length === 0) return null;
  return (
    <div className='flex flex-col gap-1 border-t pt-3 text-sm'>
      <p className='font-medium'>{t('yourSuggestions')}</p>
      <ul>
        {shown.map((suggestion) => (
          <li key={suggestion.id} className='flex justify-between gap-3'>
            <span className='wrap-anywhere'>{suggestion.name}</span>
            <span className='text-muted-foreground'>{t(suggestion.status === 'pending' ? 'pending' : 'rejected')}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** One function, so that it runs when the panel appears and not at each render. */
const focusOnce = (node: HTMLElement | null) => {
  node?.focus();
};

/** Every Tag stays where it is, and a press ticks or unticks it. */
function Picker({ attached, onToggle }: Readonly<{ attached: ReadonlySet<string>; onToggle: (tagId: string, isAttached: boolean) => void }>) {
  const { t } = useTranslation('book');
  const id = useId();
  const tags = useTags();
  const [text, setText] = useState('');
  // On a phone, the keyboard would cover the choices: the panel takes the focus instead of the field.
  const [isTouch] = useState(() => matchMedia('(pointer: coarse)').matches);
  if (!tags.data) return tags.isError ? <LoadFailure error={tags.error} onRetry={() => void tags.refetch()} /> : <Loading />;
  const typed = text.trim();
  const matching = tags.data.filter((tag) => fold(tag.name).includes(fold(typed)));
  const group = (label: string, list: typeof matching) =>
    list.length > 0 ? (
      <div className='flex flex-col gap-1.5'>
        <p className='text-xs font-medium text-muted-foreground'>{label}</p>
        <div className='flex flex-wrap gap-1.5'>
          {list.map((tag) => (
            <Button
              key={tag.id}
              type='button'
              variant='outline'
              size='sm'
              className={cn(touch, 'aria-pressed:border-primary aria-pressed:bg-primary-soft aria-pressed:text-primary-soft-foreground')}
              aria-pressed={attached.has(tag.id)}
              onClick={() => {
                onToggle(tag.id, !attached.has(tag.id));
              }}
            >
              {/* As wide ticked or not, so that no chip moves. */}
              <span aria-hidden className='flex size-4 items-center justify-center'>
                {attached.has(tag.id) ? <Check /> : <span className='size-2 rounded-full' style={{ backgroundColor: tag.color }} />}
              </span>
              {tag.name}
            </Button>
          ))}
        </div>
      </div>
    ) : null;

  return (
    <div ref={isTouch ? focusOnce : undefined} tabIndex={-1} className='flex flex-col gap-3 rounded-lg bg-secondary p-4 focus-ring'>
      <div className='flex flex-col gap-1.5'>
        <Label htmlFor={id}>{t('findTag')}</Label>
        <Input
          id={id}
          autoFocus={!isTouch}
          autoComplete='off'
          maxLength={LIMITS.tagName}
          className={field}
          value={text}
          onChange={(event) => {
            setText(event.target.value);
          }}
        />
      </div>
      {group(
        t('tags'),
        matching.filter((tag) => !tag.is_mood),
      )}
      {group(
        t('moods'),
        matching.filter((tag) => tag.is_mood),
      )}
      {typed && matching.length === 0 ? <Suggest key={typed} name={typed} /> : null}
      <Suggestions />
    </div>
  );
}

/** Your Tags, Moods apart, attached and detached in place. */
export function Tags({ item }: Readonly<{ item: OwnLibraryItem }>) {
  const { t } = useTranslation('book');
  const toggle = useToggleTag(item);
  const { editing, open, close, opener } = useEditing();
  const isPicking = editing !== null;
  const unsaved = useUnsavedTags(item.id);
  const all = useTags(isPicking || unsaved.length > 0);
  // Each choice shows at once and flips back if refused: the latest press on a Tag says how.
  const pending = new Map(unsaved.map((press) => [press.tagId, press.attached]));
  const added = (all.data ?? []).filter((tag) => pending.get(tag.id) === true);
  const shown: Tag[] = [...item.tags.filter((tag) => !pending.has(tag.id)), ...added];
  const group = (label: string, list: Tag[], isNamed = false) =>
    list.length > 0 ? (
      <TagList label={label} isNamed={isNamed}>
        {list.map((tag) => (
          <li key={tag.id}>
            <TagPill tag={tag}>
              <button
                type='button'
                aria-label={t('removeTag', { name: tag.name })}
                className='-mr-1.5 flex size-6 cursor-pointer items-center justify-center rounded-full focus-ring hover:bg-border max-sm:size-8'
                onClick={() => {
                  toggle.mutate({ tagId: tag.id, attached: false });
                }}
              >
                <X aria-hidden className='size-3' />
              </button>
            </TagPill>
          </li>
        ))}
      </TagList>
    ) : null;

  const flip = (
    <Button
      ref={shown.length > 0 ? undefined : opener('tags')}
      variant='ghost'
      size='sm'
      className={isPicking || shown.length > 0 ? `-mr-3 ${touch}` : bare}
      aria-expanded={isPicking}
      aria-label={isPicking ? undefined : t('addTag')}
      onClick={() => {
        if (isPicking) close();
        else open('tags');
      }}
    >
      {isPicking ? null : <Plus aria-hidden />}
      {t(isPicking ? 'done' : 'short.tag')}
    </Button>
  );
  if (!isPicking && !toggle.error && shown.length === 0) return flip;

  return (
    <Section title={t('tags')} className={filled} action={flip}>
      {/* The picker shows them ticked: each Tag is on screen once. */}
      {isPicking && all.data ? null : (
        <>
          {group(
            t('tags'),
            shown.filter((tag) => !tag.is_mood),
          )}
          {group(
            t('moods'),
            shown.filter((tag) => tag.is_mood),
            true,
          )}
        </>
      )}
      {isPicking ? (
        <Picker
          attached={new Set(shown.map((tag) => tag.id))}
          onToggle={(tagId, attached) => {
            toggle.mutate({ tagId, attached });
          }}
        />
      ) : null}
      <Failure error={toggle.error} />
    </Section>
  );
}
