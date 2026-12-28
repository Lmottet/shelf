import { useQuery } from '@tanstack/react-query';
import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { listTriggers } from '@shelf/contract';
import { triggerList } from '@shelf/shared';

import { Button } from '@/components/ui/button';
import { unwrap } from '@/libs/api';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';

const route = getRouteApi('/_authenticated/_frame/admin/discord/triggers/');

export function useTriggers() {
  return useQuery(triggerList.options((signal) => unwrap(listTriggers({ signal }))));
}

/** Every Trigger, by first keyword. */
export function Triggers() {
  const { t } = useTranslation('discord');
  const { q = '' } = route.useSearch();
  const navigate = route.useNavigate();
  const triggers = useTriggers();

  return (
    <ContentList
      title={t('triggers.title')}
      empty={t('triggers.empty')}
      create={
        <Button asChild>
          <Link to='/admin/discord/triggers/new'>{t('triggers.create')}</Link>
        </Button>
      }
      query={triggers}
      texts={(trigger) => [...trigger.keywords, trigger.reply]}
      filter={q}
      onFilter={(filter) => void navigate({ search: { q: filter || undefined }, replace: true })}
      row={(trigger) => (
        <div className='flex flex-col gap-1'>
          <Link to='/admin/discord/triggers/$triggerId' params={{ triggerId: trigger.id }} className='font-medium wrap-break-word underline'>
            {trigger.keywords.join(', ')}
          </Link>
          <p className='text-muted-foreground line-clamp-2 text-sm wrap-break-word whitespace-pre-line'>{trigger.reply}</p>
          <ScopeSummary scope={trigger} />
        </div>
      )}
    />
  );
}
