import { useQuery } from '@tanstack/react-query';

import { createBirthday, deleteBirthday, listBirthdays, replaceBirthday, type BirthdayInput } from '@shelf/contract';
import { birthdayList } from '@shelf/shared';

import { unwrap } from '@/libs/api';

export function useBirthdays() {
  return useQuery(birthdayList.options((signal) => unwrap(listBirthdays({ signal }))));
}

/** Replaces the Birthday with this id, or creates one. */
export function saveBirthday(id: string | undefined, input: BirthdayInput) {
  return id === undefined ? unwrap(createBirthday(input)) : unwrap(replaceBirthday(id, input));
}

export function removeBirthday(id: string) {
  return unwrap(deleteBirthday(id));
}
