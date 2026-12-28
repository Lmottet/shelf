import { useId } from 'react';

import { useTranslation } from 'react-i18next';

import type { Guild } from '@shelf/contract/model';
import { CLUB_TIME_ZONE, errorMessageKey } from '@shelf/shared';

import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader } from '@/components/ui/card';
import { Label } from '@/components/ui/label';
import { Switch } from '@/components/ui/switch';
import { useEndSilence, useRemoveGuild, useResetNextSong, useUpdateGuild } from '@/domain/guild/queries';

import { ChannelPicker } from './ChannelPicker';

const SWITCHES = [
  ['commands_enabled', 'commandsEnabled'],
  ['reactions_enabled', 'reactionsEnabled'],
  ['birthdays_enabled', 'birthdaysEnabled'],
  ['songs_enabled', 'songsEnabled'],
  ['book_club_enabled', 'bookClubEnabled'],
] as const;

/** A silence lasts hours: its day of the week and time say when it ends. */
function dayAndTime(at: string, language: string) {
  return new Intl.DateTimeFormat(language, { weekday: 'long', hour: 'numeric', minute: '2-digit', timeZone: CLUB_TIME_ZONE }).format(new Date(at));
}

/** A Song is days away: its date says which. */
function dateAndTime(at: string, language: string) {
  return new Intl.DateTimeFormat(language, {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
    hour: 'numeric',
    minute: '2-digit',
    timeZone: CLUB_TIME_ZONE,
  }).format(new Date(at));
}

/** One Guild: its settings while the bot is in it, its deletion once the bot has left. */
export function GuildCard({ guild }: Readonly<{ guild: Guild }>) {
  const { t, i18n } = useTranslation(['discord', 'errors']);
  const id = useId();
  // Saved at once.
  const update = useUpdateGuild(guild.id);
  const removal = useRemoveGuild(guild.id);
  const silenceEnd = useEndSilence(guild.id);
  const songReset = useResetNextSong(guild.id);
  // These answer with the whole Guild: one at a time, the silence's end included.
  const isSaving = update.isPending || silenceEnd.isPending || songReset.isPending;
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
          <AlertDialog>
            <AlertDialogTrigger asChild>
              <Button variant='outline' className='self-start' disabled={removal.isPending}>
                {t('delete')}
              </Button>
            </AlertDialogTrigger>
            <AlertDialogContent>
              <AlertDialogHeader>
                <AlertDialogTitle>{t('deleteTitle', { name: guild.name })}</AlertDialogTitle>
                <AlertDialogDescription>{t('deleteWarning')}</AlertDialogDescription>
              </AlertDialogHeader>
              <AlertDialogFooter>
                <AlertDialogCancel>{t('cancel')}</AlertDialogCancel>
                <AlertDialogAction
                  variant='destructive'
                  onClick={() => {
                    removal.mutate();
                  }}
                >
                  {t('deleteConfirm')}
                </AlertDialogAction>
              </AlertDialogFooter>
            </AlertDialogContent>
          </AlertDialog>
        ) : (
          <>
            {guild.silenced_until ? (
              <div className='flex flex-wrap items-center justify-between gap-3'>
                <p>{t('silentUntil', { when: dayAndTime(guild.silenced_until, i18n.language) })}</p>
                <Button
                  variant='outline'
                  disabled={isSaving}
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
                  checked={guild[field]}
                  disabled={isSaving}
                  onCheckedChange={(checked) => {
                    update.mutate({ [field]: checked });
                  }}
                />
              </div>
            ))}
            {guild.songs_enabled && guild.next_song_at ? (
              <div className='flex flex-wrap items-center justify-between gap-3'>
                <p>{t('nextSong', { when: dateAndTime(guild.next_song_at, i18n.language) })}</p>
                <Button
                  variant='outline'
                  disabled={isSaving}
                  onClick={() => {
                    songReset.mutate();
                  }}
                >
                  {t('resetNextSong')}
                </Button>
              </div>
            ) : null}
            <ChannelPicker
              guild={guild}
              disabled={isSaving}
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
