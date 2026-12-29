import { getRouteApi, Link } from '@tanstack/react-router';

import { useTranslation } from 'react-i18next';

import { Button } from '@/components/ui/button';
import { useTriggers } from '@/domain/discord-content/queries';

import { ContentList } from '../content/ContentList';
import { ScopeSummary } from '../content/ScopeSummary';

const route = getRouteApi('/_authenticated/_frame/admin/discord/triggers/');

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
          <p className='line-clamp-2 text-sm wrap-break-word whitespace-pre-line text-muted-foreground'>{trigger.reply}</p>
          <ScopeSummary scope={trigger} />
        </div>
      )}
    />
  );
}
