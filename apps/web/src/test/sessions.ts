import { http, HttpResponse } from 'msw';

import { getListSessionsUrl } from '@shelf/contract';

import { apiUrl } from './api';

/** `GET /me/sessions` with nothing in it, for tests that only pass through the Profile. */
export function quietSessions() {
  return [http.get(apiUrl(getListSessionsUrl()), () => HttpResponse.json([]))];
}
