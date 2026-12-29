import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Loading } from '@/components/feedback/Loading';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useGuilds } from '@/domain/guild/queries';

import { sortedIds, type Scope } from './scope';

interface ScopeFieldProps {
  value: Scope;
  onChange: (scope: Scope) => void;
  /** What is wrong with the choice, already translated. */
  error: string | undefined;
  /** False for a kind that must always name its Guilds. */
  allowAll?: boolean;
}

/** "All Guilds" or "Only these", with a box per Guild. Left Guilds are marked. */
export function ScopeField({ value, onChange, error, allowAll = true }: Readonly<ScopeFieldProps>) {
  const { t } = useTranslation('discord');
  const id = useId();
  const guilds = useGuilds();
  const isListed = !allowAll || !value.all_guilds;

  const toggle = (guildId: string, isChecked: boolean) => {
    const others = value.guild_ids.filter((other) => other !== guildId);
    onChange({ ...value, guild_ids: isChecked ? sortedIds([...others, guildId]) : others });
  };

  return (
    <fieldset className='flex flex-col gap-2' aria-describedby={error ? `${id}-error` : undefined}>
      <legend className='mb-2 text-sm font-medium'>{t('content.scope')}</legend>
      {allowAll
        ? [true, false].map((all) => (
            <label key={String(all)} className='flex items-center gap-2'>
              <input
                type='radio'
                name={id}
                className='size-4 accent-primary'
                checked={value.all_guilds === all}
                onChange={() => {
                  onChange({ ...value, all_guilds: all });
                }}
              />
              {all ? t('content.allGuilds') : t('content.onlyThese')}
            </label>
          ))
        : null}
      {isListed ? (
        <div className={allowAll ? 'flex flex-col gap-2 pl-6' : 'flex flex-col gap-2'}>
          {guilds.data?.map((guild) => (
            <label key={guild.id} className='flex items-center gap-2'>
              <input
                type='checkbox'
                className='size-4 accent-primary'
                checked={value.guild_ids.includes(guild.id)}
                onChange={(event) => {
                  toggle(guild.id, event.target.checked);
                }}
              />
              <span className='min-w-0 wrap-break-word'>{guild.name}</span>
              {guild.left_at ? <Badge variant='outline'>{t('left')}</Badge> : null}
            </label>
          ))}
          {guilds.isPending ? <Loading className='py-1' /> : null}
          {guilds.data?.length === 0 ? <p className='text-sm text-muted-foreground'>{t('empty')}</p> : null}
          {guilds.isLoadingError ? (
            <>
              <ErrorAlert>{t('content.guildsError')}</ErrorAlert>
              <Button type='button' variant='outline' className='self-start' onClick={() => void guilds.refetch()}>
                {t('content.retry')}
              </Button>
            </>
          ) : null}
        </div>
      ) : null}
      {error ? (
        <p id={`${id}-error`} className='text-sm text-destructive'>
          {error}
        </p>
      ) : null}
    </fieldset>
  );
}
