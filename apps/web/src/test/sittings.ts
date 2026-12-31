import { http, HttpResponse } from 'msw';

import { getGetRunningSittingUrl, getListSittingsUrl } from '@shelf/contract';

import { apiUrl } from './api';

/** No timer running, and no reading time on any Reading. */
export function quietSittings() {
  return [
    http.get(apiUrl(getGetRunningSittingUrl()), () => HttpResponse.json({ sitting: null })),
    http.get(apiUrl(getListSittingsUrl(':id', ':readingId')), () => HttpResponse.json([])),
  ];
}
