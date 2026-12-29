import type { MouseEvent, ReactNode } from 'react';

import { ArrowUpDown, Check, ChevronDown, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { OwnLibraryItem, Tag } from '@shelf/contract/model';

import { AddressInput } from '@/components/base/AddressInput';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { useLanguage } from '@/libs/i18n';

import { formats, isMatch, noFilters, ownerships, statuses, tagsOn, type Criteria, type Sort } from './criteria';
import { toggled, useActiveFilters } from './use-active-filters';

const searchId = 'list-search';

/** Before the button pressed from the keyboard goes: a pointer would only get a phone's keyboard up. */
export function refocusSearch(event: MouseEvent) {
  if (event.detail === 0) document.querySelector<HTMLElement>(`#${searchId}`)?.focus();
}

function Menu({ label, isIconOnPhone, children }: Readonly<{ label: ReactNode; isIconOnPhone?: boolean; children: ReactNode }>) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant='outline' className={isIconOnPhone ? 'max-sm:size-11 max-sm:px-0' : 'max-sm:h-11 max-sm:gap-1'}>
          {isIconOnPhone ? <ArrowUpDown aria-hidden className='sm:hidden' /> : null}
          <span className={isIconOnPhone ? 'max-sm:sr-only' : undefined}>{label}</span>
          <ChevronDown aria-hidden className={isIconOnPhone ? 'max-sm:hidden' : undefined} />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align='start' className='min-w-48'>
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** A choice that can be ticked without closing its menu. */
function Choice({ checked, count, onToggle, children }: Readonly<{ checked: boolean; count?: number; onToggle: () => void; children: ReactNode }>) {
  return (
    <DropdownMenuCheckboxItem
      className='max-sm:min-h-11'
      checked={checked}
      onCheckedChange={onToggle}
      onSelect={(event) => {
        event.preventDefault();
      }}
    >
      {/* The empty box says several can be ticked; the tick is drawn in it. */}
      <span aria-hidden className='pointer-events-none absolute left-2 size-3.5 rounded-[4px] border border-muted-foreground' />
      {children}
      {count === undefined ? null : (
        <span aria-hidden className='tabular ml-auto pl-4 text-xs text-muted-foreground'>
          {count}
        </span>
      )}
    </DropdownMenuCheckboxItem>
  );
}

interface ToolbarProps {
  criteria: Criteria;
  sort: Sort;
  sorts: readonly Sort[];
  onChange: (change: Criteria) => void;
  onSort: (sort: Sort) => void;
  /** Nothing matches: the list itself offers to clear. */
  isEmpty: boolean;
  /** The books of the list, to filter. Left out, the list has no filters. */
  items?: readonly OwnLibraryItem[];
}

/** Search, sort and, on My library, the filters, with those in use listed under them. */
export function Toolbar({ criteria, sort, sorts, onChange, onSort, isEmpty, items }: Readonly<ToolbarProps>) {
  const language = useLanguage();
  const { t } = useTranslation(['library', 'domain']);
  const tags = items ? tagsOn(items, language) : undefined;

  const active = useActiveFilters(criteria, tags ?? []);
  /** How many books a choice would show, the search and the other filters still applied. */
  const countWith = (change: Criteria) => items?.filter((item) => isMatch(item, { ...criteria, ...change })).length;

  // The whole list decides whether the toggle shows, so that it never goes while pressed.
  const isToggleShown = items?.some((item) => item.reading_status === 'reading') ?? false;
  const isOnlyReading = criteria.status?.length === 1 && criteria.status[0] === 'reading';

  // The pressed toggle already says it.
  const chips = active.filter((chip) => !(isToggleShown && isOnlyReading && chip.key === 'reading'));

  const tagGroup = (label: string, group: Tag[]) =>
    group.length > 0 ? (
      <>
        <DropdownMenuSeparator />
        <DropdownMenuLabel>{label}</DropdownMenuLabel>
        {group.map((tag) => (
          <Choice
            key={tag.id}
            checked={criteria.tags?.includes(tag.id) ?? false}
            // Tags narrow: this one on top of those picked.
            count={countWith({ tags: [...new Set([...(criteria.tags ?? []), tag.id])] })}
            onToggle={() => {
              onChange({ tags: toggled(criteria.tags, tag.id) });
            }}
          >
            {tag.name}
          </Choice>
        ))}
      </>
    ) : null;

  return (
    <div className='sticky top-0 z-20 -mx-2 -my-2 flex flex-col gap-2 bg-background p-2'>
      <div className='flex flex-wrap gap-1.5 sm:gap-2'>
        <AddressInput
          id={searchId}
          type='search'
          aria-label={t('toolbar.search')}
          placeholder={t('toolbar.searchHint')}
          value={criteria.q ?? ''}
          onChange={(q) => {
            onChange({ q: q || undefined });
          }}
          // Beside the sort's 44 px button on a phone.
          className='w-[calc(100%-3.125rem)] max-sm:h-11 sm:w-80'
        />
        <Menu
          isIconOnPhone
          label={
            <>
              <span className='text-muted-foreground'>{t('toolbar.sort')}</span> {t(`toolbar.sorts.${sort}`)}
            </>
          }
        >
          <DropdownMenuRadioGroup
            value={sort}
            onValueChange={(value) => {
              const picked = sorts.find((one) => one === value);
              if (picked) onSort(picked);
            }}
          >
            {sorts.map((one) => (
              <DropdownMenuRadioItem key={one} value={one} className='max-sm:min-h-11'>
                {t(`toolbar.sorts.${one}`)}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </Menu>
        {tags ? (
          // Its own row on a phone, wrapping so that none is off screen; part of the row above from 640 px.
          <div className='flex w-full flex-wrap gap-1.5 sm:contents'>
            {isToggleShown ? (
              <Button
                variant='outline'
                aria-pressed={isOnlyReading}
                // It stands alone for what is filtered, with no chip: a tick and the accent, not a shade.
                className='aria-pressed:border-primary aria-pressed:bg-accent max-sm:h-11 max-sm:gap-1'
                onClick={() => {
                  onChange({ status: isOnlyReading ? undefined : ['reading'] });
                }}
              >
                {isOnlyReading ? <Check aria-hidden /> : null}
                {t('domain:readingStatus.reading')}
                <span aria-hidden className='tabular text-muted-foreground'>
                  {countWith({ status: ['reading'] })}
                </span>
              </Button>
            ) : null}
            <Menu label={t('toolbar.status')}>
              {statuses.map((status) => (
                <Choice
                  key={status}
                  checked={criteria.status?.includes(status) ?? false}
                  count={countWith({ status: [status] })}
                  onToggle={() => {
                    onChange({ status: toggled(criteria.status, status) });
                  }}
                >
                  {t(`domain:readingStatus.${status}`)}
                </Choice>
              ))}
            </Menu>
            <Menu label={t('toolbar.filters')}>
              <DropdownMenuLabel>{t('toolbar.ownership')}</DropdownMenuLabel>
              {ownerships.map((own) => (
                <Choice
                  key={own}
                  checked={criteria.own?.includes(own) ?? false}
                  count={countWith({ own: [own] })}
                  onToggle={() => {
                    onChange({ own: toggled(criteria.own, own) });
                  }}
                >
                  {t(`toolbar.${own}`)}
                </Choice>
              ))}
              {/* Apart from the two above: it narrows them, where they widen each other. */}
              <DropdownMenuSeparator />
              <Choice
                checked={criteria.lent ?? false}
                count={countWith({ lent: true })}
                onToggle={() => {
                  onChange({ lent: criteria.lent ? undefined : true });
                }}
              >
                {t('toolbar.lentOnly')}
              </Choice>
              <DropdownMenuSeparator />
              <DropdownMenuLabel>{t('toolbar.format')}</DropdownMenuLabel>
              {formats.map((format) => (
                <Choice
                  key={format}
                  checked={criteria.format?.includes(format) ?? false}
                  count={countWith({ format: [format] })}
                  onToggle={() => {
                    onChange({ format: toggled(criteria.format, format) });
                  }}
                >
                  {t(`domain:format.${format}`)}
                </Choice>
              ))}
              {tagGroup(
                t('toolbar.tags'),
                tags.filter((tag) => !tag.is_mood),
              )}
              {tagGroup(
                t('toolbar.moods'),
                tags.filter((tag) => tag.is_mood),
              )}
            </Menu>
          </div>
        ) : null}
      </div>
      {chips.length > 0 ? (
        <div className='flex items-center gap-2 sm:flex-wrap'>
          {/* The chips scroll on a phone; "Clear all" stays in view beside them. */}
          <div className='-m-1 flex min-w-0 gap-2 overflow-x-auto p-1 sm:contents'>
            {chips.map(({ key, name, without }) => (
              <Button
                key={key}
                variant='secondary'
                size='sm'
                className='rounded-full max-sm:h-11'
                aria-label={t('toolbar.remove', { name })}
                onClick={(event) => {
                  refocusSearch(event);
                  onChange(without);
                }}
              >
                {name}
                <X aria-hidden />
              </Button>
            ))}
          </div>
          {isEmpty ? null : (
            <Button
              variant='link'
              size='sm'
              className='max-sm:h-11'
              onClick={(event) => {
                refocusSearch(event);
                onChange({ ...noFilters, q: undefined });
              }}
            >
              {t('toolbar.clear')}
            </Button>
          )}
        </div>
      ) : null}
    </div>
  );
}
