import { useEffect, useId, useRef } from 'react';

import { ArrowDown, ArrowUp, Plus, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { AuthorRef } from '@shelf/contract/model';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useAuthorSearch } from '@/domain/author/queries';
import { useDebounced } from '@/hooks/use-debounced';
import { fold } from '@/utils/fold';

/** An Author picked, or a new one typed: the latter has no id yet. */
export type ChosenAuthor = AuthorRef | { id?: undefined; name: string };

const isSame = (a: string, b: string) => fold(a) === fold(b);

/** Adds an Author to the list once, reusing one of the suggested by the same name. */
export function withAuthor(chosen: readonly ChosenAuthor[], typed: string, suggested: readonly AuthorRef[] = []): ChosenAuthor[] {
  const name = typed.trim();
  return !name || chosen.some((author) => isSame(author.name, name))
    ? [...chosen]
    : [...chosen, suggested.find((author) => isSame(author.name, name)) ?? { name }];
}

interface AuthorsFieldProps {
  chosen: readonly ChosenAuthor[];
  onChange: (chosen: ChosenAuthor[]) => void;
  typed: string;
  onType: (typed: string) => void;
  /** The order can be changed: the list is numbered, with a way up and down. */
  isOrdered?: boolean;
}

/** The Authors of a book, suggested as you type so that the same one isn't created twice. */
export function AuthorsField({ chosen, onChange, typed, onType, isOrdered = false }: Readonly<AuthorsFieldProps>) {
  const { t } = useTranslation('editionFields');
  const id = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const name = typed.trim();
  const search = useAuthorSearch(useDebounced(name));
  const suggested = name ? (search.data ?? []).filter((author) => chosen.every((other) => other.id !== author.id)) : [];
  const isNew = name !== '' && [...suggested, ...chosen].every((author) => !isSame(author.name, name));

  const listRef = useRef<HTMLOListElement>(null);
  const refocusRef = useRef<string>(null);

  // A row moved takes its buttons with it, which drops the focus.
  useEffect(() => {
    if (!refocusRef.current) return;
    listRef.current?.querySelector<HTMLElement>(`[data-move="${CSS.escape(refocusRef.current)}"]`)?.focus();
    refocusRef.current = null;
  }, [chosen]);

  const move = (from: number, by: -1 | 1) => {
    const next = [...chosen];
    const [moved] = next.splice(from, 1);
    if (!moved || from + by < 0 || from + by > next.length) return;
    next.splice(from + by, 0, moved);
    refocusRef.current = `${moved.id ?? moved.name}:${by}`;
    onChange(next);
  };

  const remove = (author: ChosenAuthor) => {
    onChange(chosen.filter((other) => other !== author));
    inputRef.current?.focus();
  };

  const pick = (author: ChosenAuthor) => {
    onChange([...chosen, author]);
    onType('');
    inputRef.current?.focus();
  };

  return (
    <div className='flex flex-col gap-2'>
      <Label id={`${id}-label`} htmlFor={id}>
        {t('authors')}
      </Label>
      {isOrdered && chosen.length > 0 ? (
        <ol ref={listRef} aria-labelledby={`${id}-label`} className='flex flex-col divide-y border-y'>
          {chosen.map((author, index) => (
            <li key={author.id ?? author.name} className='flex items-center gap-3 py-1'>
              <span className='tabular w-5 shrink-0 text-right text-sm text-muted-foreground'>{index + 1}</span>
              <span className='min-w-0 flex-1 wrap-anywhere'>{author.name}</span>
              <span className='flex shrink-0'>
                {([-1, 1] as const).map((by) => (
                  <Button
                    key={by}
                    type='button'
                    variant='ghost'
                    size='icon-sm'
                    className='aria-disabled:opacity-40 max-sm:size-11'
                    data-move={`${author.id ?? author.name}:${by}`}
                    aria-label={t(by === -1 ? 'moveUp' : 'moveDown', { name: author.name })}
                    // Not `disabled`, which would drop the focus of one that reached the end.
                    aria-disabled={index + by < 0 || index + by >= chosen.length}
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
                  aria-label={t('removeAuthor', { name: author.name })}
                  onClick={() => {
                    remove(author);
                  }}
                >
                  <X aria-hidden />
                </Button>
              </span>
            </li>
          ))}
        </ol>
      ) : null}
      {!isOrdered && chosen.length > 0 ? (
        <ul className='flex flex-wrap gap-2'>
          {chosen.map((author) => (
            <li key={author.id ?? author.name}>
              <Badge className='gap-1 py-1 whitespace-normal'>
                {author.name}
                <button
                  type='button'
                  className='-my-1 -mr-1 rounded-full p-1.5 focus-ring hover:bg-card'
                  aria-label={t('removeAuthor', { name: author.name })}
                  onClick={() => {
                    remove(author);
                  }}
                >
                  <X aria-hidden className='size-3.5' />
                </button>
              </Badge>
            </li>
          ))}
        </ul>
      ) : null}
      <Input
        ref={inputRef}
        id={id}
        autoComplete='off'
        aria-describedby={`${id}-hint`}
        value={typed}
        onChange={(event) => {
          onType(event.target.value);
        }}
        onKeyDown={(event) => {
          // Enter takes the name, rather than saving the book.
          if (!name || event.key !== 'Enter') return;
          event.preventDefault();
          onChange(withAuthor(chosen, name, suggested));
          onType('');
        }}
      />
      <p id={`${id}-hint`} className='text-xs text-muted-foreground'>
        {t('authorsHint')}
      </p>
      {name ? (
        <div className='flex flex-wrap gap-2'>
          {suggested.slice(0, 6).map((author) => (
            <Button
              key={author.id}
              type='button'
              variant='secondary'
              size='sm'
              className='h-auto min-h-8 whitespace-normal max-sm:min-h-11'
              onClick={() => {
                pick(author);
              }}
            >
              {author.name}
            </Button>
          ))}
          {isNew ? (
            <Button
              type='button'
              variant='outline'
              size='sm'
              className='h-auto min-h-8 whitespace-normal max-sm:min-h-11'
              onClick={() => {
                pick({ name });
              }}
            >
              <Plus aria-hidden />
              {t('addAuthor', { name })}
            </Button>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
