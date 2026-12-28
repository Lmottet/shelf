import { useQuery } from '@tanstack/react-query';

import { createTrigger, deleteTrigger, listTriggers, replaceTrigger, type TriggerInput } from '@shelf/contract';
import { triggerList } from '@shelf/shared';

import { unwrap } from '@/libs/api';

export function useTriggers() {
  return useQuery(triggerList.options((signal) => unwrap(listTriggers({ signal }))));
}

/** Replaces the Trigger with this id, or creates one. */
export function saveTrigger(id: string | undefined, input: TriggerInput) {
  return id === undefined ? unwrap(createTrigger(input)) : unwrap(replaceTrigger(id, input));
}

export function removeTrigger(id: string) {
  return unwrap(deleteTrigger(id));
}
