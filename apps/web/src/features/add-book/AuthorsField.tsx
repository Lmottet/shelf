import { useId, useRef } from 'react';

import { Plus, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { AuthorRef } from '@shelf/contract/model';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { useAuthorSearch } from '@/domain/author/queries';
import { fold } from '@/utils/fold';
import { useDebounced } from '@/utils/use-debounced';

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
}

/** The Authors of a book, suggested as you type so that the same one isn't created twice. */
export function AuthorsField({ chosen, onChange, typed, onType }: Readonly<AuthorsFieldProps>) {
  const { t } = useTranslation('addBook');
  const id = useId();
  const inputRef = useRef<HTMLInputElement>(null);
  const name = typed.trim();
  const search = useAuthorSearch(useDebounced(name));
  const suggested = name ? (search.data ?? []).filter((author) => chosen.every((other) => other.id !== author.id)) : [];
  const isNew = name !== '' && [...suggested, ...chosen].every((author) => !isSame(author.name, name));

  const pick = (author: ChosenAuthor) => {
    onChange([...chosen, author]);
    onType('');
    inputRef.current?.focus();
  };

  return (
    <div className='flex flex-col gap-2'>
      <Label htmlFor={id}>{t('manual.authors')}</Label>
      {chosen.length > 0 ? (
        <ul className='flex flex-wrap gap-2'>
          {chosen.map((author) => (
            <li key={author.id ?? author.name}>
              <Badge className='gap-1 py-1 whitespace-normal'>
                {author.name}
                <button
                  type='button'
                  className='-my-1 -mr-1 rounded-full p-1.5 focus-ring hover:bg-card'
                  aria-label={t('manual.removeAuthor', { name: author.name })}
                  onClick={() => {
                    onChange(chosen.filter((other) => other !== author));
                    inputRef.current?.focus();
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
        {t('manual.authorsHint')}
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
              {t('manual.addAuthor', { name })}
            </Button>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
