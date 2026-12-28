import { useId } from 'react';

import { useMutation, useQueryClient } from '@tanstack/react-query';

import { useTranslation } from 'react-i18next';

import { deleteGuild, endSilence, resetNextSong, updateGuild, type Guild, type UpdateGuild } from '@shelf/contract';
import { CLUB_TIME_ZONE, discordContentKeys, errorMessageKey, guildKeys } from '@shelf/shared';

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
import { unwrap } from '@/libs/api';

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
  const queryClient = useQueryClient();
  const id = useId();

  const showSaved = async (saved: Guild) => {
    // A refetch begun while saving could answer later, with the old settings.
    await queryClient.cancelQueries({ queryKey: guildKeys.list() });
    queryClient.setQueryData(guildKeys.list(), (guilds) => guilds?.map((other) => (other.id === saved.id ? saved : other)));
  };
  // Saved at once. One change at a time, so that a late answer cannot undo a newer one.
  const update = useMutation({
    mutationFn: (change: UpdateGuild) => unwrap(updateGuild(guild.id, change)),
    onMutate: () => queryClient.cancelQueries({ queryKey: guildKeys.list() }),
    onSuccess: showSaved,
    // The Guild may be gone. Not awaited: the message must not wait for the list.
    onError: () => {
      void queryClient.invalidateQueries({ queryKey: guildKeys.list() });
    },
  });
  const removal = useMutation({
    mutationFn: () => unwrap(deleteGuild(guild.id)),
    onSuccess: async () => {
      // As above: a late list must not bring the card back.
      await queryClient.cancelQueries({ queryKey: guildKeys.list() });
      queryClient.setQueryData(guildKeys.list(), (guilds) => guilds?.filter((other) => other.id !== guild.id));
      // Entries shown in it have lost it.
      void queryClient.invalidateQueries({ queryKey: discordContentKeys.all });
    },
    // Refused: the bot may be back in the Guild.
    onError: () => {
      void queryClient.invalidateQueries({ queryKey: guildKeys.list() });
    },
  });
  const silenceEnd = useMutation({
    mutationFn: () => unwrap(endSilence(guild.id)),
    onSuccess: async () => {
      // As above: a late list must not bring the silence back.
      await queryClient.cancelQueries({ queryKey: guildKeys.list() });
      queryClient.setQueryData(guildKeys.list(), (guilds) =>
        guilds?.map((other) => (other.id === guild.id ? { ...other, silenced_until: null } : other)),
      );
    },
    onError: () => {
      void queryClient.invalidateQueries({ queryKey: guildKeys.list() });
    },
  });
  const songReset = useMutation({
    mutationFn: () => unwrap(resetNextSong(guild.id)),
    onMutate: () => queryClient.cancelQueries({ queryKey: guildKeys.list() }),
    onSuccess: showSaved,
    onError: () => {
      void queryClient.invalidateQueries({ queryKey: guildKeys.list() });
    },
  });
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
