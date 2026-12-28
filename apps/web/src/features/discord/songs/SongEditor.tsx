import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import { createSong, deleteSong, replaceSong, type Song } from '@shelf/contract';
import { ApiError, songList } from '@shelf/shared';

import { NotFound } from '@/components/feedback/NotFound';
import { FormControl, FormField, FormItem, FormLabel, FormMessage } from '@/components/ui/form';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { unwrap } from '@/libs/api';

import { EntryEditor } from '../content/EntryEditor';
import { Loaded } from '../content/Loaded';
import { scopeOf, sentScope, useGuilds, type Scope } from '../content/scope';
import { ScopeFormField } from '../content/ScopeFormField';
import { MESSAGE_CHARS, textRule } from '../content/text-rule';
import { useSongs } from './Songs';

interface Values {
  name: string;
  body: string;
  scope: Scope;
}

const nameRule = textRule(50, { required: 'songs.nameRequired', tooLong: 'songs.nameTooLong' });
const bodyRule = textRule(MESSAGE_CHARS, { required: 'songs.bodyRequired', tooLong: 'songs.bodyTooLong' });

/** The page of a new Song. */
export function NewSong() {
  return <SongForm />;
}

const route = getRouteApi('/_authenticated/_frame/admin/discord/songs/$songId');

/** The page of one Song, found in the list: the API has no single read. */
export function EditSong() {
  const { songId } = route.useParams();
  return (
    <Loaded query={useSongs()}>
      {(songs) => {
        const song = songs.find((other) => other.id === songId);
        return song ? <SongForm key={song.id} song={song} /> : <NotFound />;
      }}
    </Loaded>
  );
}

function SongForm({ song }: Readonly<{ song?: Song }>) {
  const { t } = useTranslation('discord');
  const guilds = useGuilds();
  // Read once: a refetch must not undo what is being typed.
  const form = useForm<Values>({
    defaultValues: {
      name: song?.name ?? '',
      body: song?.body ?? '',
      scope: scopeOf(song),
    },
  });
  // A field error holds the message's key, translated when shown.
  type MessageKey = Exclude<ReturnType<typeof nameRule> | ReturnType<typeof bodyRule>, true> | 'songs.nameTaken';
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
      refused={(error) => (error instanceof ApiError && error.code === 'conflict' ? { field: 'name', message: 'songs.nameTaken' } : undefined)}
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
      <ScopeFormField />
    </EntryEditor>
  );
}
