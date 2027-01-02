import { getRouteApi } from '@tanstack/react-router';

import { useForm } from 'react-hook-form';
import { useTranslation } from 'react-i18next';

import type { Song } from '@shelf/contract/model';
import { ApiError, LIMITS } from '@shelf/shared';

import { Loaded } from '@/components/feedback/Loaded';
import { NotFound } from '@/components/feedback/NotFound';
import { Field } from '@/components/form/Field';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { songs, useSongs } from '@/domain/discord-content/queries';
import { useGuilds } from '@/domain/guild/queries';

import { EntryEditor } from '../content/EntryEditor';
import { scopeOf, sentScope, type Scope } from '../content/scope';
import { ScopeFormField } from '../content/ScopeFormField';
import { textRule } from '../content/text-rule';

interface Values {
  name: string;
  body: string;
  scope: Scope;
}

const nameRule = textRule(LIMITS.discordName, { required: 'songs.nameRequired', tooLong: 'songs.nameTooLong' });
const bodyRule = textRule(LIMITS.message, { required: 'songs.bodyRequired', tooLong: 'songs.bodyTooLong' });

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

  return (
    <EntryEditor
      title={song ? t('songs.edit') : t('songs.create')}
      form={form}
      content={songs}
      listTo='/admin/discord/songs'
      save={({ name, body, scope }) => {
        const input = { name, body, ...sentScope(scope, guilds.data) };
        return songs.save(song?.id, input);
      }}
      refused={(error) => (error instanceof ApiError && error.code === 'conflict' ? { field: 'name', message: 'songs.nameTaken' } : undefined)}
      {...(song ? { removal: { id: song.id, title: t('songs.deleteTitle', { name: song.name }), remove: () => songs.remove(song.id) } } : {})}
    >
      <Field control={form.control} name='name' label={t('songs.name')} messageValues={{ max: LIMITS.discordName }} rules={{ validate: nameRule }}>
        {(field) => <Input autoComplete='off' {...field} />}
      </Field>
      <Field control={form.control} name='body' label={t('songs.body')} messageValues={{ max: LIMITS.message }} rules={{ validate: bodyRule }}>
        {(field) => <Textarea rows={8} {...field} />}
      </Field>
      <ScopeFormField />
    </EntryEditor>
  );
}
