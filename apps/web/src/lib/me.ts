import { me } from '@shelf/contract';
import { meQueryOptions } from '@shelf/shared';

import { unwrap } from './api';

/** The signed-in User (`GET /me`), the one query every screen shares for it. */
export const meQuery = meQueryOptions((signal) => unwrap(me({ signal })));
