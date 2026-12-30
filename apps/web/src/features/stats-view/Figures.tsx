import { useState } from 'react';

import { useTranslation } from 'react-i18next';

import type { GoalUnit, LibraryStats, MonthStats } from '@shelf/contract/model';

import { useMinutesLength } from '@/features/library-item/wording';
import { useLanguage } from '@/libs/i18n';
import { cn } from '@/utils/cn';
import { formatList, formatMonth } from '@/utils/format';

/** One bar a month, each said in words to a screen reader and on hover. */
function Chart({ months, unit }: Readonly<{ months: readonly MonthStats[]; unit: GoalUnit }>) {
  const { t } = useTranslation('stats');
  const language = useLanguage();
  const count = (month: MonthStats) => (unit === 'books' ? month.books_finished : month.pages_read);
  const most = Math.max(1, ...months.map((month) => count(month)));
  const number = new Intl.NumberFormat(language);

  return (
    <ul aria-label={t(unit === 'books' ? 'chart.books' : 'chart.pages')} className='flex h-28 gap-1.5'>
      {months.map((month) => {
        const name = formatMonth(month.month, language);
        const said = t(unit === 'books' ? 'chart.monthBooks' : 'chart.monthPages', { month: name, count: count(month) });
        return (
          <li key={month.month} title={said} className='flex min-w-0 flex-1 flex-col items-center gap-1'>
            <span aria-hidden className='flex w-full flex-1 flex-col items-center justify-end border-b'>
              {/* Twelve narrow columns hold every count of books, but only the largest count of pages. */}
              {count(month) > 0 && (unit === 'books' || count(month) === most) ? (
                <span className='tabular text-xs text-muted-foreground'>{number.format(count(month))}</span>
              ) : null}
              <span
                className={cn('w-full rounded-t-sm bg-primary transition-[height] duration-150 ease-out', count(month) > 0 && 'min-h-0.5')}
                style={{ height: `${(count(month) / most) * 75}%` }}
              />
            </span>
            <span aria-hidden className='text-xs text-muted-foreground uppercase'>
              {name.slice(0, 1)}
            </span>
            <span className='sr-only'>{said}</span>
          </li>
        );
      })}
    </ul>
  );
}

/** Chapters read and time listened, each only above zero: a detail of the pages, not more of them. */
function OwnUnits({ stats }: Readonly<{ stats: LibraryStats }>) {
  const { t } = useTranslation('stats');
  const language = useLanguage();
  const length = useMinutesLength();
  const said = [
    stats.chapters_read > 0 ? t('figures.chapters', { count: stats.chapters_read }) : null,
    stats.minutes_listened > 0 ? t('figures.listened', { time: length(stats.minutes_listened) }) : null,
  ].filter((part) => part !== null);
  if (said.length === 0) return null;
  const list = formatList(said, language);

  return <p className='tabular text-sm'>{t(stats.pages_read > 0 ? 'figures.withinPages' : 'figures.alone', { list })}</p>;
}

/** Books finished and pages read; in a year, pressing one of the two draws it by month. */
export function Figures({ stats, isByMonth }: Readonly<{ stats: LibraryStats; isByMonth: boolean }>) {
  const { t } = useTranslation('stats');
  const language = useLanguage();
  const [picked, setPicked] = useState<GoalUnit | null>(null);
  const unit = picked ?? stats.goal?.unit ?? 'books';
  const number = new Intl.NumberFormat(language);
  const figures = [
    { key: 'books', value: stats.books_finished, label: t('figures.books', { count: stats.books_finished }) },
    { key: 'pages', value: stats.pages_read, label: t('figures.pages', { count: stats.pages_read }) },
  ] as const;
  const missing = [
    { key: 'figures.noPageCount', count: stats.finished_without_page_count },
    { key: 'figures.noChapterCount', count: stats.finished_without_chapter_count },
    { key: 'figures.noDuration', count: stats.finished_without_duration },
  ] as const;

  return (
    <div className='flex flex-col gap-3'>
      <div className={cn('grid grid-cols-2 gap-1', isByMonth && 'rounded-xl bg-secondary p-1')}>
        {figures.map(({ key, value, label }) => {
          const content = (
            <>
              <span className='tabular text-2xl font-semibold'>{number.format(value)}</span>
              <span className='text-sm'>{label}</span>
            </>
          );
          return isByMonth ? (
            <button
              key={key}
              type='button'
              aria-pressed={unit === key}
              className='flex cursor-pointer flex-col items-start rounded-lg px-3 py-2 text-left focus-ring aria-pressed:bg-card aria-pressed:shadow-xs aria-pressed:ring-1 aria-pressed:ring-primary'
              onClick={() => {
                setPicked(key);
              }}
            >
              {content}
            </button>
          ) : (
            <p key={key} className='flex flex-col'>
              {content}
            </p>
          );
        })}
      </div>
      <OwnUnits stats={stats} />
      {missing.map(({ key, count }) =>
        count > 0 ? (
          <p key={key} className='text-xs text-muted-foreground'>
            {t(key, { count })}
          </p>
        ) : null,
      )}
      {isByMonth && stats.months ? <Chart months={stats.months} unit={unit} /> : null}
    </div>
  );
}
