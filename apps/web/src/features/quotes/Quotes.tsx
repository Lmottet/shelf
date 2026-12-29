import { useState } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { useBeside } from '@/capabilities/navigation/beside/Beside';
import { useReturnFocus } from '@/capabilities/navigation/beside/use-return-focus';
import { AddressInput } from '@/components/base/AddressInput';
import { ToolbarMenu } from '@/components/base/ToolbarMenu';
import { LoadFailure } from '@/components/feedback/LoadFailure';
import { Loading } from '@/components/feedback/Loading';
import { TitleNote } from '@/components/layout/TitleNote';
import { Button } from '@/components/ui/button';
import { DropdownMenuRadioGroup, DropdownMenuRadioItem } from '@/components/ui/dropdown-menu';
import { useOwnQuotes } from '@/domain/library-item/record';
import { useLanguage } from '@/libs/i18n';
import { rememberedSort, rememberSort } from '@/libs/remembered-sort';

import { QuoteEntry, quoteTitleId } from './QuoteEntry';
import { quoteSorts, searchQuotes, sortQuotes, type QuoteSort } from './quotes';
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
  const { keep, pick } = useBeside();
  const openedFrom = useReturnFocus(quotes.data !== undefined);
  const [copied, setCopied] = useState<{ id: string; how: 'copied' | 'failed' } | null>(null);
  if (quotes.isPending) return <Loading />;
  if (quotes.isLoadingError) return <LoadFailure error={quotes.error} onRetry={() => void quotes.refetch()} />;

  if (quotes.data.length === 0) {
    return (
      <div className='flex flex-col items-center gap-4 py-16 text-center'>
        <p className='text-lg'>{t('empty')}</p>
        <Button asChild variant='outline' className='max-sm:h-11'>
          <Link to='/library'>{t('toLibrary')}</Link>
        </Button>
      </div>
    );
  }

  const sort = asked ?? rememberedSort('quotes', quoteSorts) ?? 'newest';
  const shown = sortQuotes(searchQuotes(quotes.data, q ?? ''), sort, language);
  const isSearching = Boolean(q?.trim());

  const copy = async (id: string, text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied({ id, how: 'copied' });
    } catch {
      setCopied({ id, how: 'failed' });
    }
  };

  return (
    <div className='flex flex-col gap-6'>
      <TitleNote>{t('count', { count: quotes.data.length })}</TitleNote>
      <div className='sticky top-0 z-20 -mx-2 -my-2 flex gap-2 bg-background p-2'>
        <AddressInput
          id={searchId}
          type='search'
          aria-label={t('search')}
          placeholder={t('searchHint')}
          value={q ?? ''}
          onChange={(typed) => {
            onSearch({ q: typed || undefined });
          }}
          className='min-w-0 flex-1 max-sm:h-11 sm:w-80 sm:flex-none'
        />
        <ToolbarMenu
          isIconOnPhone
          label={
            <>
              <span className='text-muted-foreground'>{t('sort')}</span> {t(`sorts.${sort}`)}
            </>
          }
        >
          <DropdownMenuRadioGroup
            value={sort}
            onValueChange={(value) => {
              const picked = quoteSorts.find((one) => one === value);
              if (!picked) return;
              rememberSort('quotes', picked);
              onSearch({ sort: picked });
            }}
          >
            {quoteSorts.map((one) => (
              <DropdownMenuRadioItem key={one} value={one} className='max-sm:min-h-11'>
                {t(`sorts.${one}`)}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </ToolbarMenu>
      </div>
      {/* Always there, so that what it then says is announced. */}
      <p role='status' className='tabular text-sm text-muted-foreground empty:sr-only'>
        {isSearching && shown.length > 0 ? t('countMatching', { shown: shown.length, count: quotes.data.length }) : null}
      </p>
      {shown.length === 0 ? (
        <div className='flex flex-col items-center gap-4 py-16 text-center'>
          <p role='status'>{t('noMatch')}</p>
          <Button
            variant='outline'
            className='max-sm:h-11'
            onClick={() => {
              document.querySelector<HTMLElement>(`#${searchId}`)?.focus();
              onSearch({ q: undefined });
            }}
          >
            {t('clear')}
          </Button>
        </div>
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
                openedFrom(quoteTitleId(quote.id));
                keep(<QuotesBeside ids={shown.map((one) => one.id)} />, '/books/');
                pick({ key: quote.id, pathname: `/books/${quote.edition.id}` });
              }}
            />
          ))}
        </ul>
      )}
    </div>
  );
}
