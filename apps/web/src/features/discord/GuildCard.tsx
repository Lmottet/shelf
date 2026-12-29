import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import type { Guild } from '@shelf/contract/model';
import { errorMessageKey } from '@shelf/shared';

import { ConfirmDialog } from '@/components/feedback/ConfirmDialog';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { useChosenGuild, useEndSilence, useRemoveGuild, useResetNextSong, useUpdateGuild } from '@/domain/guild/queries';
import { useLanguage } from '@/libs/i18n';
import { formatDateAndTime, formatWeekdayAndTime } from '@/utils/format';

import { ChannelPicker } from './ChannelPicker';

const SWITCHES = [
  ['commands_enabled', 'commandsEnabled'],
  ['reactions_enabled', 'reactionsEnabled'],
  ['birthdays_enabled', 'birthdaysEnabled'],
  ['songs_enabled', 'songsEnabled'],
  ['book_club_enabled', 'bookClubEnabled'],
] as const;

/** One Guild: its settings while the bot is in it, its deletion once the bot has left. */
export function GuildCard({ guild }: Readonly<{ guild: Guild }>) {
  const language = useLanguage();
  const { t } = useTranslation(['discord', 'errors']);
  const id = useId();
  // Switches and the channel save at once, and stay usable meanwhile.
  const chosen = useChosenGuild(guild);
  const update = useUpdateGuild(guild.id);
  const removal = useRemoveGuild(guild.id);
  const silenceEnd = useEndSilence(guild.id);
  const songReset = useResetNextSong(guild.id);
  // Only the last action tried has something to say: an older refusal is past.
  const { error } = [removal, silenceEnd, songReset].reduce<{ submittedAt: number; error: Error | null }>(
    (last, next) => (next.submittedAt > last.submittedAt ? next : last),
    update,
  );

  return (
    <Card>
      <CardHeader className='flex items-center justify-between gap-3'>
        <h3 className='min-w-0 font-semibold wrap-break-word'>{guild.name}</h3>
        {guild.left_at ? <Badge variant='outline'>{t('left')}</Badge> : null}
      </CardHeader>
      <CardContent className='flex flex-col gap-3'>
        {guild.left_at ? (
          <ConfirmDialog
            trigger={
              <Button variant='outline' className='self-start' disabled={removal.isPending}>
                {t('delete')}
              </Button>
            }
            title={t('deleteTitle', { name: guild.name })}
            description={t('deleteWarning')}
            cancel={t('cancel')}
            confirm={t('deleteConfirm')}
            onConfirm={() => {
              removal.mutate();
            }}
          />
        ) : (
          <>
            {guild.silenced_until ? (
              <div className='flex flex-wrap items-center justify-between gap-3'>
                <p>{t('silentUntil', { when: formatWeekdayAndTime(guild.silenced_until, language) })}</p>
                <Button
                  variant='outline'
                  disabled={silenceEnd.isPending}
                  onClick={() => {
                    silenceEnd.mutate();
                  }}
                >
                  {t('endSilence')}
                </Button>
              </div>
            ) : null}
            {SWITCHES.map(([field, label]) => (
              <div key={field} className='flex items-center justify-between gap-3'>
                <Label htmlFor={`${id}-${field}`}>{t(label)}</Label>
                <Switch
                  id={`${id}-${field}`}
                  checked={chosen[field]}
                  onCheckedChange={(checked) => {
                    update.mutate({ [field]: checked });
                  }}
                />
              </div>
            ))}
            {guild.songs_enabled && guild.next_song_at ? (
              <div className='flex flex-wrap items-center justify-between gap-3'>
                <p>{t('nextSong', { when: formatDateAndTime(guild.next_song_at, language) })}</p>
                <Button
                  variant='outline'
                  disabled={songReset.isPending}
                  onClick={() => {
                    songReset.mutate();
                  }}
                >
                  {t('resetNextSong')}
                </Button>
              </div>
            ) : null}
            <ChannelPicker
              guild={chosen}
              onPick={(channel) => {
                update.mutate({ post_channel_id: channel });
              }}
            />
          </>
        )}
        {error ? <ErrorAlert>{t(errorMessageKey(error))}</ErrorAlert> : null}
      </CardContent>
    </Card>
  );
}
