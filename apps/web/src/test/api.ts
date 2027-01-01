import { http, HttpResponse } from 'msw';

import { getGetMeUrl, type Me, type Problem } from '@shelf/contract';

import { env } from '@/libs/env';

/** The absolute URL the app calls for a contract path, e.g. `apiUrl(getGetMeUrl())`. */
export function apiUrl(path: string): string {
  return env.VITE_API_URL + path;
}

/** Holds a handler's answer until the test releases it. */
export function aHold() {
  const { promise, resolve } = Promise.withResolvers<undefined>();
  return {
    released: promise,
    release: () => {
      resolve(undefined);
    },
  };
}

/** A signed-in User as `GET /me` returns it. */
export function aMe(overrides: Partial<Me> = {}): Me {
  return {
    id: '01936f7e-0000-7000-8000-000000000001',
    email: 'ada@example.com',
    google_name: 'Ada Lovelace',
    display_name: 'Ada',
    role: 'member',
    language: 'fr',
    organiser: false,
    ...overrides,
  };
}

/** A Problem body as the API sends it. */
export function aProblem(status: number, code: Problem['code'], overrides: Partial<Problem> = {}): Problem {
  return { type: `urn:shelf:problem:${code}`, status, code, title: code, detail: `${code} (test)`, request_id: 'req-test', ...overrides };
}

/** A Problem response with the API's content type. */
export function problemResponse(problem: Problem) {
  return HttpResponse.json(problem, { status: problem.status, headers: { 'content-type': 'application/problem+json' } });
}

/** `GET /me` answers with this User, or with a Problem (e.g. `aProblem(401, 'unauthenticated')` for no Session). */
export function meHandler(result: Me | Problem) {
  return http.get(apiUrl(getGetMeUrl()), () => ('code' in result ? problemResponse(result) : HttpResponse.json(result)));
}
