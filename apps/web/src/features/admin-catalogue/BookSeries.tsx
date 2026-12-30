import { useId, useRef, useState } from 'react';

import { Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import type { Edition } from '@shelf/contract/model';

import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { SeriesForm } from '@/features/edition-fields/SeriesForm';

/** The Series the book is in. Each change saves on its own, in the dialog of the book page. */
export function BookSeries({ edition }: Readonly<{ edition: Edition }>) {
  const { t } = useTranslation('adminCatalogue');
  const titleId = useId();
  // A new one, or that of a Series.
  const [open, setOpen] = useState<'new' | { seriesId: string } | null>(null);
  const openerRef = useRef<HTMLElement | null>(null);
  const newButtonRef = useRef<HTMLButtonElement>(null);
  const entry = typeof open === 'object' && open ? edition.series.find((series) => series.series_id === open.seriesId) : undefined;
  const isOpen = open === 'new' || entry !== undefined;
  const close = () => {
    setOpen(null);
  };

  return (
    <section aria-labelledby={titleId} className='flex flex-col items-start gap-3 border-t pt-5'>
      <h2 id={titleId} className='font-serif text-2xl font-semibold tracking-tight'>
        {t('book.series')}
      </h2>
      {edition.series.length === 0 ? (
        <p>{t('book.noSeries')}</p>
      ) : (
        <ul className='w-full divide-y border-y'>
          {edition.series.map((series) => {
            const position = series.label ?? series.position;
            return (
              <li key={series.series_id} className='flex items-center justify-between gap-3 py-2'>
                <div className='flex min-w-0 flex-col items-start'>
                  <Link
                    to='/admin/catalogue/series/$seriesId'
                    params={{ seriesId: series.series_id }}
                    className='rounded-sm font-medium wrap-anywhere text-primary focus-ring hover:underline max-sm:py-2'
                  >
                    {series.name}
                  </Link>
                  {position == null || position === '' ? null : (
                    <span className='tabular text-sm text-muted-foreground'>{t('book.seriesPosition', { position })}</span>
                  )}
                </div>
                <Button
                  variant='ghost'
                  size='sm'
                  className='max-sm:h-11'
                  aria-label={t('book.editSeries', { name: series.name })}
                  onClick={(event) => {
                    openerRef.current = event.currentTarget;
                    setOpen({ seriesId: series.series_id });
                  }}
                >
                  {t('book.edit')}
                </Button>
              </li>
            );
          })}
        </ul>
      )}
      <Button
        ref={newButtonRef}
        variant='outline'
        className='max-sm:h-11'
        onClick={(event) => {
          openerRef.current = event.currentTarget;
          setOpen('new');
        }}
      >
        {t('book.addSeries')}
      </Button>
      <Dialog
        open={isOpen}
        onOpenChange={(next) => {
          if (!next) close();
        }}
      >
        <DialogContent
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            // The row of a Series just removed is gone.
            (openerRef.current?.isConnected ? openerRef.current : newButtonRef.current)?.focus();
          }}
        >
          <DialogHeader>
            <DialogTitle>{entry ? t('book.editSeries', { name: entry.name }) : t('book.addSeries')}</DialogTitle>
            <DialogDescription>{edition.title}</DialogDescription>
          </DialogHeader>
          {isOpen ? <SeriesForm edition={edition} entry={entry} onClose={close} /> : null}
        </DialogContent>
      </Dialog>
    </section>
  );
}
