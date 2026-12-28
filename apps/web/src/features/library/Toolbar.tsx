import type { MouseEvent, ReactNode } from 'react';

import { ChevronDown, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';

import type { Tag } from '@shelf/contract/model';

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

import { formats, noFilters, ownerships, statuses, type Criteria, type Sort } from './criteria';

const searchId = 'list-search';

/** Before the button pressed from the keyboard goes: a pointer would only get a phone's keyboard up. */
export function refocusSearch(event: MouseEvent) {
  if (event.detail === 0) document.querySelector<HTMLElement>(`#${searchId}`)?.focus();
}

function Menu({ label, children }: Readonly<{ label: ReactNode; children: ReactNode }>) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant='outline' className='max-sm:gap-0.5 max-sm:text-[0.8125rem] max-sm:has-[>svg]:px-1.5'>
          {label}
          <ChevronDown aria-hidden />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align='start' className='min-w-48'>
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** A choice that can be ticked without closing its menu. */
function Choice({ checked, onToggle, children }: Readonly<{ checked: boolean; onToggle: () => void; children: ReactNode }>) {
  return (
    <DropdownMenuCheckboxItem
      checked={checked}
      onCheckedChange={onToggle}
      onSelect={(event) => {
        event.preventDefault();
      }}
    >
      {children}
    </DropdownMenuCheckboxItem>
  );
}

/** The values with `value` added, or taken out; none is left out of the address. */
function toggled<T>(values: readonly T[] | undefined, value: T): T[] | undefined {
  const next = values?.includes(value) ? values.filter((one) => one !== value) : [...(values ?? []), value];
  return next.length > 0 ? next : undefined;
}

interface ToolbarProps {
  criteria: Criteria;
  sort: Sort;
  sorts: readonly Sort[];
  onChange: (change: Criteria) => void;
  onSort: (sort: Sort) => void;
  /** Nothing matches: the list itself offers to clear. */
  isEmpty: boolean;
  /** The Tags on your books. Left out, the list has no filters. */
  tags?: Tag[];
}

/** Search, sort and, on My library, the filters, with those in use listed under them. */
export function Toolbar({ criteria, sort, sorts, onChange, onSort, isEmpty, tags }: Readonly<ToolbarProps>) {
  const { t } = useTranslation(['library', 'domain']);

  const active: { key: string; name: string; without: Criteria }[] = [
    ...(criteria.status ?? []).map((status) => ({
      key: status,
      name: t(`domain:readingStatus.${status}`),
      without: { status: toggled(criteria.status, status) },
    })),
    ...(criteria.own ?? []).map((own) => ({ key: own, name: t(`toolbar.${own}`), without: { own: toggled(criteria.own, own) } })),
    ...(criteria.lent ? [{ key: 'lent', name: t('toolbar.lent'), without: { lent: undefined } }] : []),
    ...(tags ?? [])
      .filter((tag) => criteria.tags?.includes(tag.id))
      .map((tag) => ({ key: tag.id, name: tag.name, without: { tags: toggled(criteria.tags, tag.id) } })),
    ...(criteria.format ?? []).map((format) => ({
      key: format,
      name: t(`domain:format.${format}`),
      without: { format: toggled(criteria.format, format) },
    })),
  ];

  const tagGroup = (label: string, group: Tag[]) =>
    group.length > 0 ? (
      <>
        <DropdownMenuSeparator />
        <DropdownMenuLabel>{label}</DropdownMenuLabel>
        {group.map((tag) => (
          <Choice
            key={tag.id}
            checked={criteria.tags?.includes(tag.id) ?? false}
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
    <div className='flex flex-col gap-3'>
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
          className='w-full sm:w-80'
        />
        <Menu
          label={
            <>
              <span className='sr-only'>{t('toolbar.sort')}</span>
              {t(`toolbar.sorts.${sort}`)}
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
              <DropdownMenuRadioItem key={one} value={one}>
                {t(`toolbar.sorts.${one}`)}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </Menu>
        {tags ? (
          <>
            <Menu label={t('toolbar.status')}>
              {statuses.map((status) => (
                <Choice
                  key={status}
                  checked={criteria.status?.includes(status) ?? false}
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
                  onToggle={() => {
                    onChange({ own: toggled(criteria.own, own) });
                  }}
                >
                  {t(`toolbar.${own}`)}
                </Choice>
              ))}
              <Choice
                checked={criteria.lent ?? false}
                onToggle={() => {
                  onChange({ lent: criteria.lent ? undefined : true });
                }}
              >
                {t('toolbar.lent')}
              </Choice>
              <DropdownMenuSeparator />
              <DropdownMenuLabel>{t('toolbar.format')}</DropdownMenuLabel>
              {formats.map((format) => (
                <Choice
                  key={format}
                  checked={criteria.format?.includes(format) ?? false}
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
          </>
        ) : null}
      </div>
      {active.length > 0 ? (
        <div className='flex flex-wrap items-center gap-2'>
          {active.map(({ key, name, without }) => (
            <Button
              key={key}
              variant='secondary'
              size='sm'
              className='rounded-full'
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
          {isEmpty ? null : (
            <Button
              variant='link'
              size='sm'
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
