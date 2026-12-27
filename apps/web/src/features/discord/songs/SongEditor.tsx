import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { createSong, deleteSong, replaceSong, type Song } from '@shelf/contract';
import { ApiError, errorMessageKey, songList } from '@shelf/shared';

import { ErrorAlert } from '@/components/ErrorAlert';
import { NotFound } from '@/components/NotFound';
import { FormControl, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { unwrap } from '@/lib/api';

import { EntryEditor } from '../content/EntryEditor';
import { sentScope, sortedIds, useGuilds, type Scope } from '../content/scope';
import { ScopeField } from '../content/ScopeField';
import { textRule } from '../content/text-rule';
import { useSongs } from './Songs';

interface Values {
  name: string;
  body: string;
  scope: Scope;
}

const nameRule = textRule(50, { required: 'songs.nameRequired', tooLong: 'songs.nameTooLong' });
const bodyRule = textRule(2000, { required: 'songs.bodyRequired', tooLong: 'songs.bodyTooLong' });

/** The page of a new Song. */
export function NewSong() {
  return <SongForm />;
}

const route = getRouteApi('/_authenticated/_frame/admin/discord/songs/$songId');

/** The page of one Song, found in the list: the API has no single read. */
export function EditSong() {
  const { t } = useTranslation(['discord', 'errors']);
  const { songId } = route.useParams();
  const songs = useSongs();
  if (songs.isPending) return <p className='text-muted-foreground'>{t('loading')}</p>;
  if (songs.isLoadingError) return <ErrorAlert>{t(errorMessageKey(songs.error))}</ErrorAlert>;
  const song = songs.data.find((other) => other.id === songId);
  return song ? <SongForm key={song.id} song={song} /> : <NotFound />;
}

function SongForm({ song }: Readonly<{ song?: Song }>) {
  const { t } = useTranslation('discord');
  const guilds = useGuilds();
  // Read once: a refetch must not undo what is being typed.
  const form = useForm<Values>({
    defaultValues: {
      name: song?.name ?? '',
      body: song?.body ?? '',
      scope: { all_guilds: song?.all_guilds ?? true, guild_ids: sortedIds(song?.guild_ids ?? []) },
    },
  });
  // A field error holds the message's key, translated when shown.
  type MessageKey = Exclude<ReturnType<typeof nameRule> | ReturnType<typeof bodyRule>, true> | 'songs.nameTaken' | 'content.scopeRequired';
  const message = (error: string | undefined) => (error ? t(error as MessageKey) : undefined);

  return (
    <EntryEditor
      title={song ? t('songs.edit') : t('songs.create')}
      form={form}
      listKey={songList.key()}
      listTo='/admin/discord/songs'
      save={({ name, body, scope }) => {
        const input = { name, body, ...sentScope(scope, guilds.data) };
        return song ? unwrap(replaceSong(song.id, input)) : unwrap(createSong(input));
      }}
      refused={(error) => {
        if (!(error instanceof ApiError && error.code === 'conflict')) return false;
        if (form.getFieldState('name').error?.message !== 'songs.nameTaken') {
          form.setError('name', { message: 'songs.nameTaken' }, { shouldFocus: true });
        }
        return true;
      }}
      {...(song ? { removal: { id: song.id, title: t('songs.deleteTitle', { name: song.name }), remove: () => unwrap(deleteSong(song.id)) } } : {})}
    >
      <FormField
        control={form.control}
        name='name'
        rules={{ validate: nameRule }}
        render={({ field, fieldState }) => (
          <FormItem>
            <FormLabel>{t('songs.name')}</FormLabel>
            <FormControl>
              <Input autoComplete='off' {...field} />
            </FormControl>
            <FormMessage>{message(fieldState.error?.message)}</FormMessage>
          </FormItem>
        )}
      />
      <FormField
        control={form.control}
        name='body'
        rules={{ validate: bodyRule }}
        render={({ field, fieldState }) => (
          <FormItem>
            <FormLabel>{t('songs.body')}</FormLabel>
            <FormControl>
              <Textarea rows={8} {...field} />
            </FormControl>
            <FormMessage>{message(fieldState.error?.message)}</FormMessage>
          </FormItem>
        )}
      />
      <FormField
        control={form.control}
        name='scope'
        rules={{
          validate: (scope) => {
            const sent = sentScope(scope, guilds.data);
            return sent.all_guilds || sent.guild_ids.length > 0 || 'content.scopeRequired';
          },
        }}
        render={({ field, fieldState }) => <ScopeField value={field.value} onChange={field.onChange} error={message(fieldState.error?.message)} />}
      />
    </EntryEditor>
  );
}
