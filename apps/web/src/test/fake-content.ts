import { http, HttpResponse } from 'msw';

import { apiUrl } from './api';

interface ContentUrls {
  list: string;
  create: string;
  replace: (id: string) => string;
  remove: (id: string) => string;
}

/**
 * The API of one kind of content an Admin writes for the bot: its list, and saving and removing
 * an entry, over entries held in memory. `sent` and `deleted` say what a screen asked for.
 */
export function fakeContent<Input extends object, Entry extends Input & { id: string }>(
  entries: Entry[],
  urls: ContentUrls,
  { newId, listed = (held) => held }: { newId: string; listed?: (held: Entry[]) => object },
) {
  const state = { entries, sent: [] as Input[], deleted: [] as string[] };
  const read = async (request: Request) => {
    const input = (await request.json()) as Input;
    state.sent.push(input);
    return input;
  };
  const listUrl = apiUrl(urls.list);
  const postUrl = apiUrl(urls.create);
  const replaceUrl = apiUrl(urls.replace(':id'));
  const goneUrl = apiUrl(urls.remove(':id'));
  const handlers = [
    http.get(listUrl, () => HttpResponse.json(listed(state.entries))),
    http.post(postUrl, async ({ request }) => {
      const saved = { id: newId, ...(await read(request)) } as Entry;
      state.entries = [...state.entries, saved];
      return HttpResponse.json(saved, { status: 201 });
    }),
    http.put<{ id: string }>(replaceUrl, async ({ request, params }) => {
      const saved = { id: params.id, ...(await read(request)) } as Entry;
      state.entries = state.entries.map((other) => (other.id === params.id ? saved : other));
      return HttpResponse.json(saved);
    }),
    http.delete<{ id: string }>(goneUrl, ({ params }) => {
      state.deleted.push(params.id);
      state.entries = state.entries.filter((other) => other.id !== params.id);
      return new HttpResponse(null, { status: 204 });
    }),
  ];
  return { state, handlers };
}
