import { useMutation, useQuery, useQueryClient, type QueryKey } from '@tanstack/react-query';

import {
  createBirthday,
  createCommandReply,
  createRandomReply,
  createSong,
  createTrigger,
  deleteBirthday,
  deleteCommandReply,
  deleteRandomReply,
  deleteSong,
  deleteTrigger,
  listBirthdays,
  listCommandReplies,
  listRandomReplies,
  listSongs,
  listTriggers,
  replaceBirthday,
  replaceCommandReply,
  replaceRandomReply,
  replaceSong,
  replaceTrigger,
  type BirthdayInput,
  type CommandReply,
  type CommandReplyInput,
  type CommandReplyList,
  type RandomReplyInput,
  type SongInput,
  type TriggerInput,
} from '@shelf/contract';
import { birthdayList, commandReplyList, randomReplyList, songList, triggerList } from '@shelf/shared';

import { unwrap } from '@/libs/api';
import type { Subject } from '@/libs/invalidation';

// What Admins write for the Discord bot: five kinds, each one list, saved and removed the same way.

interface Entry {
  id: string;
}

export type Change<Saved extends Entry = Entry> = (entries: Saved[]) => Saved[];

/** What it takes to show a change to one kind of content before the API is asked again. */
export interface Content<Saved extends Entry = Entry> {
  key: QueryKey;
  /** What a change to this kind modifies, and its list shows. */
  subject: Subject;
  /** Applies a change to the entries in what the cache holds. */
  change: (held: unknown, change: Change<Saved>) => unknown;
}

function content<Saved extends Entry, Input>(
  subject: Subject,
  key: QueryKey,
  calls: {
    create: (input: Input) => Promise<Saved>;
    replace: (id: string, input: Input) => Promise<Saved>;
    remove: (id: string) => Promise<unknown>;
  },
  change: Content<Saved>['change'] = (held, apply) => apply(held as Saved[]),
) {
  return {
    subject,
    key,
    change,
    /** Replaces the entry with this id, or creates one. */
    save: (id: string | undefined, input: Input) => (id === undefined ? calls.create(input) : calls.replace(id, input)),
    remove: calls.remove,
  };
}

export const songs = content('song', songList.key(), {
  create: (input: SongInput) => unwrap(createSong(input)),
  replace: (id, input) => unwrap(replaceSong(id, input)),
  remove: (id) => unwrap(deleteSong(id)),
});

export const triggers = content('trigger', triggerList.key(), {
  create: (input: TriggerInput) => unwrap(createTrigger(input)),
  replace: (id, input) => unwrap(replaceTrigger(id, input)),
  remove: (id) => unwrap(deleteTrigger(id)),
});

export const randomReplies = content('random-reply', randomReplyList.key(), {
  create: (input: RandomReplyInput) => unwrap(createRandomReply(input)),
  replace: (id, input) => unwrap(replaceRandomReply(id, input)),
  remove: (id) => unwrap(deleteRandomReply(id)),
});

export const commandReplies = content(
  'command-reply',
  commandReplyList.key(),
  {
    create: (input: CommandReplyInput) => unwrap(createCommandReply(input)),
    replace: (id, input) => unwrap(replaceCommandReply(id, input)),
    remove: (id) => unwrap(deleteCommandReply(id)),
  },
  // The replies come with the commands that can have them.
  (held, apply: Change<CommandReply>) => {
    const list = held as CommandReplyList;
    return { ...list, replies: apply(list.replies) };
  },
);

export const birthdays = content('birthday', birthdayList.key(), {
  create: (input: BirthdayInput) => unwrap(createBirthday(input)),
  replace: (id, input) => unwrap(replaceBirthday(id, input)),
  remove: (id) => unwrap(deleteBirthday(id)),
});

export function useSongs() {
  return useQuery({ ...songList.options((signal) => unwrap(listSongs({ signal }))), meta: { shows: [songs.subject] } });
}

export function useTriggers() {
  return useQuery({ ...triggerList.options((signal) => unwrap(listTriggers({ signal }))), meta: { shows: [triggers.subject] } });
}

export function useRandomReplies() {
  return useQuery({ ...randomReplyList.options((signal) => unwrap(listRandomReplies({ signal }))), meta: { shows: [randomReplies.subject] } });
}

/** What `select` takes from the list: the replies, or the commands that can have them. */
export function useCommandReplies<Selected>(select: (list: CommandReplyList) => Selected) {
  return useQuery({
    ...commandReplyList.options((signal) => unwrap(listCommandReplies({ signal }))),
    meta: { shows: [commandReplies.subject] },
    select,
  });
}

export function useBirthdays() {
  return useQuery({ ...birthdayList.options((signal) => unwrap(listBirthdays({ signal }))), meta: { shows: [birthdays.subject] } });
}

/** A change to one kind of content, saved or deleted. */
export function useContentChange<Values, Result>(
  { subject }: { subject: Subject },
  change: (values: Values) => Promise<Result>,
  handlers: { onSuccess: (result: Result) => unknown; onError?: (error: Error) => void },
) {
  return useMutation({ meta: { modifies: [subject] }, mutationFn: change, ...handlers });
}

/**
 * Shows a saved change to one kind of content at once. The change itself then has the list read
 * again, since the API orders it. `meanwhile` runs before the change shows: a page leaves a list that lacks what it shows.
 */
export function useShowChange<Saved extends Entry>({ key, change }: Content<Saved>) {
  const queryClient = useQueryClient();
  return async (apply: Change<Saved>, meanwhile: () => Promise<unknown>) => {
    await queryClient.cancelQueries({ queryKey: key });
    await meanwhile();
    queryClient.setQueryData(key, (held: unknown) => (held === undefined ? undefined : change(held, apply)));
  };
}
