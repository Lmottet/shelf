import { useState } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { useOpenFromList } from '@/capabilities/navigation/beside/use-open-from-list';
import { ListToolbar, SortMenu, ToolbarSearch } from '@/components/base/ListToolbar';
import { EmptyState } from '@/components/feedback/EmptyState';
import { Loaded } from '@/components/feedback/Loaded';
import { TitleNote } from '@/components/layout/TitleNote';
import { Button } from '@/components/ui/button';
import { useOwnQuotes } from '@/domain/library-item/record';
import { useLanguage } from '@/libs/i18n';
import { rememberedSort, rememberSort } from '@/libs/remembered-sort';

import { quoteSorts, searchQuotes, sortQuotes, type QuoteSort } from './list';
import { QuoteEntry, quoteTitleId } from './QuoteEntry';
import { QuotesBeside } from './QuotesBeside';

const searchId = 'quote-search';

interface QuotesProps {
  q: string | undefined;
  sort: QuoteSort | undefined;
  onSearch: (change: { q?: string; sort?: QuoteSort }) => void;
}

/** The passages you kept, searched and sorted in the browser. */
export function Quotes({ q, sort: asked, onSearch }: Readonly<QuotesProps>) {
  const { t } = useTranslation('quotes');
  const language = useLanguage();
  const quotes = useOwnQuotes();
  const open = useOpenFromList(quotes.data !== undefined);
  const [copied, setCopied] = useState<{ id: string; how: 'copied' | 'failed' } | null>(null);
  const copy = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied({ id, how: 'copied' });
    } catch {
      setCopied({ id, how: 'failed' });
    }
  };

  const content = (held: NonNullable<typeof quotes.data>) => {
    if (held.length === 0) {
      return (
        <EmptyState message={t('empty')}>
          <Button asChild variant='outline'>
            <Link to='/library'>{t('toLibrary')}</Link>
          </Button>
        </EmptyState>
      );
    }

    const sort = asked ?? rememberedSort('quotes', quoteSorts) ?? 'newest';
    const shown = sortQuotes(searchQuotes(held, q ?? ''), sort, language);
    const isSearching = Boolean(q?.trim());

    return (
      <div className='flex flex-col gap-6'>
        <TitleNote>{t('count', { count: held.length })}</TitleNote>
        <ListToolbar>
          <ToolbarSearch
            id={searchId}
            aria-label={t('search')}
            placeholder={t('searchHint')}
            value={q ?? ''}
            onChange={(typed) => {
              onSearch({ q: typed || undefined });
            }}
          />
          <SortMenu
            label={t('sort')}
            sort={sort}
            sorts={quoteSorts}
            byDefault='newest'
            name={(one) => t(`sorts.${one}`)}
            onSort={(picked) => {
              rememberSort('quotes', picked);
              onSearch({ sort: picked });
            }}
          />
        </ListToolbar>
        {/* Always there, so that what it then says is announced. */}
        <p role='status' className='tabular text-sm text-muted-foreground empty:sr-only'>
          {isSearching && shown.length > 0 ? t('countMatching', { shown: shown.length, count: held.length }) : null}
        </p>
        {shown.length === 0 ? (
          <EmptyState message={t('noMatch')} isAnnounced>
            <Button
              variant='outline'
              onClick={() => {
                document.querySelector<HTMLElement>(`#${searchId}`)?.focus();
                onSearch({ q: undefined });
              }}
            >
              {t('clear')}
            </Button>
          </EmptyState>
        ) : (
          <ul className='flex max-w-2xl flex-col divide-y'>
            {shown.map((quote, index) => (
              <QuoteEntry
                key={quote.id}
                quote={quote}
                number={index + 1}
                copy={copied?.id === quote.id ? copied.how : null}
                onCopy={() => void copy(quote.id, quote.text)}
                onOpen={() => {
                  open(quoteTitleId(quote.id), {
                    entries: <QuotesBeside ids={shown.map((one) => one.id)} />,
                    under: '/books/',
                    picked: { key: quote.id, pathname: `/books/${quote.edition.id}` },
                  });
                }}
              />
            ))}
          </ul>
        )}
      </div>
    );
  };

  return <Loaded query={quotes}>{content}</Loaded>;
}
