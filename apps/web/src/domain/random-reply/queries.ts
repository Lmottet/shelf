import { useQuery } from '@tanstack/react-query';

import { createRandomReply, deleteRandomReply, listRandomReplies, replaceRandomReply, type RandomReplyInput } from '@shelf/contract';
import { randomReplyList } from '@shelf/shared';

import { unwrap } from '@/libs/api';

export function useRandomReplies() {
  return useQuery(randomReplyList.options((signal) => unwrap(listRandomReplies({ signal }))));
}

/** Replaces the Random reply with this id, or creates one. */
export function saveRandomReply(id: string | undefined, input: RandomReplyInput) {
  return id === undefined ? unwrap(createRandomReply(input)) : unwrap(replaceRandomReply(id, input));
}

export function removeRandomReply(id: string) {
  return unwrap(deleteRandomReply(id));
}
