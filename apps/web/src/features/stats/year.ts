import { z } from 'zod/mini';

import { today } from '@/domain/library-item/item';
import { lenient } from '@/utils/search-param';

/** The year in the address, or all time. No year means the current one, and so does one that isn't valid. */
const aYear = z.int().check(z.gte(1), z.lte(9999));
const aChoice = z.union([z.literal('all'), aYear]);

export const statsSearch = z.object({ year: lenient(aChoice) });

export type YearChoice = z.infer<typeof statsSearch>['year'];

export const currentYear = () => Number(today().slice(0, 4));
