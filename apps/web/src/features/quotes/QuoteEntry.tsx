import { Link } from '@tanstack/react-router';

import { Check, Copy } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { QuoteWithEdition } from '@shelf/contract/model';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Button } from '@/components/ui/button';
import { Cover } from '@/components/ui/cover';
import { authorNames } from '@/domain/edition/author-names';

export const quoteTitleId = (quoteId: string) => `quote-${quoteId}`;

interface QuoteEntryProps {
  quote: QuoteWithEdition;
  /** Its place in the list, to tell the Copy buttons apart. */
  number: number;
  copy: 'copied' | 'failed' | null;
  onCopy: () => void;
  onOpen: () => void;
}

/** A passage, what you said of it, and the book it comes from. */
export function QuoteEntry({ quote, number, copy, onCopy, onOpen }: Readonly<QuoteEntryProps>) {
  const { t } = useTranslation('quotes');
  const { edition, location } = quote;
  const authors = authorNames(edition.authors);
  const at = location ? t(location.kind, { number: location.number }) : null;

  return (
    <li className='flex flex-col gap-3 py-8 first:pt-0'>
      <blockquote className='max-w-[65ch] font-serif text-lg leading-relaxed wrap-anywhere whitespace-pre-line italic'>{quote.text}</blockquote>
      {quote.comment ? <p className='max-w-[65ch] text-sm wrap-anywhere whitespace-pre-line text-muted-foreground'>{quote.comment}</p> : null}
      <div className='flex flex-wrap items-center gap-x-4 gap-y-2'>
        <div className='flex min-w-0 flex-1 basis-56 items-center gap-3'>
          <Link to='/books/$editionId' params={{ editionId: edition.id }} onClick={onOpen} tabIndex={-1} aria-hidden>
            <Cover size='xs' title={edition.title} src={edition.cover_url} seed={edition.id} />
          </Link>
          <div className='flex min-w-0 flex-col'>
            <Link
              id={quoteTitleId(quote.id)}
              to='/books/$editionId'
              params={{ editionId: edition.id }}
              onClick={onOpen}
              className='rounded-sm font-serif text-sm font-semibold wrap-anywhere focus-ring hover:underline max-sm:py-1'
            >
              {edition.title}
            </Link>
            <p className='tabular text-xs wrap-anywhere text-muted-foreground'>{[authors, at].filter(Boolean).join(' · ')}</p>
          </div>
        </div>
        <Button
          variant='outline'
          size='sm'
          className='max-sm:h-11'
          // Named by the passage it copies until it says "Copied".
          aria-label={copy === 'copied' ? undefined : t('copyQuote', { number, title: edition.title })}
          onClick={onCopy}
        >
          {copy === 'copied' ? <Check aria-hidden /> : <Copy aria-hidden />}
          {t(copy === 'copied' ? 'copied' : 'copy')}
        </Button>
        {/* Always there, so that "Copied" is announced. */}
        <span role='status' className='sr-only'>
          {copy === 'copied' ? t('copied') : null}
        </span>
      </div>
      {copy === 'failed' ? <ErrorAlert>{t('copyFailed')}</ErrorAlert> : null}
    </li>
  );
}
