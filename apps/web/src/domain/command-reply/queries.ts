import { useQuery } from '@tanstack/react-query';

import {
  createCommandReply,
  deleteCommandReply,
  listCommandReplies,
  replaceCommandReply,
  type CommandReplyInput,
  type CommandReplyList,
} from '@shelf/contract';
import { commandReplyList } from '@shelf/shared';

import { unwrap } from '@/libs/api';

/** What `select` takes from the list: the replies, or the commands that can have them. */
export function useCommandReplies<Selected>(select: (list: CommandReplyList) => Selected) {
  return useQuery({ ...commandReplyList.options((signal) => unwrap(listCommandReplies({ signal }))), select });
}

/** Replaces the Command reply with this id, or creates one. */
export function saveCommandReply(id: string | undefined, input: CommandReplyInput) {
  return id === undefined ? unwrap(createCommandReply(input)) : unwrap(replaceCommandReply(id, input));
}

export function removeCommandReply(id: string) {
  return unwrap(deleteCommandReply(id));
}
