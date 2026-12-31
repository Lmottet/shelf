import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { http, HttpResponse } from 'msw';
import { beforeEach, describe, expect, it } from 'vitest';

import {
  getConfirmBlogImageUrl,
  getCreateBlogPostUrl,
  getDeleteBlogPostUrl,
  getPublishBlogPostUrl,
  getSearchAuthorsUrl,
  getSearchEditionsUrl,
  getSearchSeriesUrl,
  getSetBlogPostReferencesUrl,
  getSignBlogImageUploadUrl,
  getUnpublishBlogPostUrl,
  getUpdateBlogPostUrl,
} from '@shelf/contract';
import type { AdminBlogPost, BlogPostChanges, NewBlogPost, Problem } from '@shelf/contract/model';

import { aMe, apiUrl, aProblem, meHandler, problemResponse } from '@/test/api';
import { aPost, POST_ID, postReads } from '@/test/blog';
import { renderApp } from '@/test/render-app';
import { server } from '@/test/server';

const en = { languages: ['en'] };
const STORAGE = 'https://storage.test/put';
const IMAGE = 'https://img.test/blog/p/one.png';

interface Refusals {
  update?: Problem;
  references?: Problem;
  publish?: Problem;
  create?: Problem;
  storage?: number;
}

/** An API holding Posts, and what was sent to it, in order. */
function fakeApi(posts: AdminBlogPost[], refusals: Refusals = {}) {
  const held = { posts, sent: [] as [string, unknown][], refusals };
  const change = (changes: Partial<AdminBlogPost>) => {
    held.posts = held.posts.map((post) => (post.id === POST_ID ? { ...post, ...changes } : post));
    return HttpResponse.json(held.posts.find((post) => post.id === POST_ID));
  };
  const me = aMe({ language: 'en', role: 'admin' });
  const newUrl = apiUrl(getCreateBlogPostUrl());
  const postUrl = apiUrl(getUpdateBlogPostUrl(':id'));
  const removalUrl = apiUrl(getDeleteBlogPostUrl(':id'));
  const referencesUrl = apiUrl(getSetBlogPostReferencesUrl(':id'));
  const publishUrl = apiUrl(getPublishBlogPostUrl(':id'));
  const unpublishUrl = apiUrl(getUnpublishBlogPostUrl(':id'));
  const signUrl = apiUrl(getSignBlogImageUploadUrl(':id'));
  const confirmUrl = apiUrl(getConfirmBlogImageUrl(':id', ':imageId'));
  const editionsUrl = apiUrl(getSearchEditionsUrl({ q: '' }).replace(/\?.*/, ''));
  const seriesUrl = apiUrl(getSearchSeriesUrl({ q: '' }).replace(/\?.*/, ''));
  const authorsUrl = apiUrl(getSearchAuthorsUrl({ q: '' }).replace(/\?.*/, ''));

  const create = async ({ request }: { request: Request }) => {
    const body = (await request.json()) as NewBlogPost;
    held.sent.push(['create', body]);
    if (held.refusals.create) return problemResponse(held.refusals.create);
    const post = aPost({ id: 'new-id', title: body.title, body: '' });
    held.posts = [...held.posts, post];
    return HttpResponse.json(post, { status: 201 });
  };
  const update = async ({ request }: { request: Request }) => {
    const body = (await request.json()) as BlogPostChanges;
    held.sent.push(['update', body]);
    if (held.refusals.update) return problemResponse(held.refusals.update);
    const changes = { ...body, poster: undefined, title: body.title ?? 'Winter reads' };
    return change(changes as Partial<AdminBlogPost>);
  };
  const setReferences = async ({ request }: { request: Request }) => {
    const body: unknown = await request.json();
    held.sent.push(['references', body]);
    return held.refusals.references ? problemResponse(held.refusals.references) : change({});
  };
  const publish = () => {
    held.sent.push(['publish', null]);
    const published = { status: 'published', slug_frozen: true, published_at: '2026-03-10T12:00:00Z' } as const;
    return held.refusals.publish ? problemResponse(held.refusals.publish) : change(published);
  };
  const unpublish = () => {
    held.sent.push(['unpublish', null]);
    return change({ status: 'draft' });
  };
  const remove = () => {
    held.sent.push(['delete', null]);
    held.posts = held.posts.filter((post) => post.id !== POST_ID);
    return new HttpResponse(null, { status: 204 });
  };
  const sign = async ({ request }: { request: Request }) => {
    const body: unknown = await request.json();
    held.sent.push(['sign', body]);
    const upload = { image_id: 'one', upload_url: STORAGE, headers: { 'Content-Type': 'image/png' }, expires_at: '2026-03-10T12:00:00Z' };
    return HttpResponse.json(upload, { status: 201 });
  };
  const store = () => new HttpResponse(null, { status: held.refusals.storage ?? 200 });
  const reads = postReads(() => held.posts);

  server.use(
    meHandler(me),
    ...reads,
    http.post(newUrl, create),
    http.patch(postUrl, update),
    http.put(referencesUrl, setReferences),
    http.post(publishUrl, publish),
    http.post(unpublishUrl, unpublish),
    http.delete(removalUrl, remove),
    http.post(signUrl, sign),
    http.put(STORAGE, store),
    http.post(confirmUrl, () => HttpResponse.json({ image_id: 'one', url: IMAGE })),
    http.get(editionsUrl, () => HttpResponse.json({ editions: [] })),
    http.get(seriesUrl, () => HttpResponse.json([])),
    http.get(authorsUrl, () => HttpResponse.json([{ id: 'ursula', name: 'Ursula K. Le Guin' }])),
  );
  return held;
}

beforeEach(() => {
  localStorage.clear();
});

async function openPost() {
  const app = renderApp(`/admin/blog/${POST_ID}`, en);
  await screen.findByRole('heading', { level: 1, name: 'Winter reads' });
  return app;
}

const text = () => screen.getByRole<HTMLTextAreaElement>('textbox', { name: 'Text' });
const preview = () => screen.getByRole('region', { name: 'Preview' });
const button = (name: string) => screen.getByRole('button', { name });

describe('the list of Posts', () => {
  it('puts drafts before published Posts, with what each says', async () => {
    fakeApi([
      aPost({ id: 'a', title: 'Out already', status: 'published', published_at: '2026-03-10T12:00:00Z', updated_at: '2026-03-12T12:00:00Z' }),
      aPost({ id: 'b', title: 'Still writing', language: 'fr' }),
    ]);
    renderApp('/admin/blog', en);

    const drafts = await screen.findByRole('region', { name: 'Drafts' });
    expect(within(drafts).getByRole('link', { name: 'Still writing' })).toBeVisible();
    expect(within(drafts).getByText('Français')).toBeVisible();
    const published = screen.getByRole('region', { name: 'Published' });
    expect(within(published).getByText('Published on March 10, 2026')).toBeVisible();
    expect(within(published).getByText('Updated March 12, 2026')).toBeVisible();
  });

  it('says there is none, and opens the draft it creates', async () => {
    const api = fakeApi([]);
    const { user, router } = renderApp('/admin/blog', en);

    await screen.findByText('No post yet.');
    await user.click(button('New post'));
    await user.type(screen.getByLabelText('Title'), 'Spring');
    await user.click(button('Create the draft'));

    await screen.findByRole('heading', { level: 1, name: 'Spring' });
    expect(router.state.location.pathname).toBe('/admin/blog/new-id');
    expect(api.sent).toEqual([['create', { title: 'Spring', language: 'en' }]]);
  });

  it('says under the field why a title is refused', async () => {
    const api = fakeApi([], { create: aProblem(422, 'validation') });
    const { user } = renderApp('/admin/blog', en);

    await user.click(await screen.findByRole('button', { name: 'New post' }));
    await user.click(button('Create the draft'));
    expect(screen.getByLabelText('Title')).toHaveAccessibleDescription('Give the post a title.');

    await user.type(screen.getByLabelText('Title'), 'Spring');
    await user.click(button('Create the draft'));
    await waitFor(() => {
      expect(screen.getByLabelText('Title')).toHaveAccessibleDescription('Some of the information is not valid.');
    });
    expect(api.sent).toHaveLength(1);
  });
});

describe('writing a Post', () => {
  it('previews what is typed, in the Post’s language, and saves only what changed', async () => {
    const api = fakeApi([aPost({ language: 'fr', body: 'Bonjour.', rating: 4 })]);
    const { user } = await openPost();

    expect(within(preview()).getByText('Par Ada')).toBeVisible();
    expect(button('Save')).toBeDisabled();

    await user.type(text(), ' <b>Trois</b> **livres**.');
    expect(await within(preview()).findByText('livres')).toBeVisible();
    // Raw HTML shows as text (ADR 0013).
    expect(within(preview()).getByText(/<b>Trois<\/b>/)).toBeVisible();

    await user.click(button('Save'));
    expect(await screen.findByText('Saved.')).toBeVisible();
    expect(api.sent).toEqual([['update', { body: 'Bonjour. <b>Trois</b> **livres**.' }]]);
    expect(button('Save')).toBeDisabled();
  });

  it('has buttons and shortcuts that write the Markdown', async () => {
    fakeApi([aPost({ body: 'word' })]);
    const { user } = await openPost();

    text().setSelectionRange(0, 4);
    await user.click(button('Bold (Ctrl+B)'));
    expect(text()).toHaveValue('**word**');

    await user.keyboard('{Control>}i{/Control}');
    expect(text()).toHaveValue('***word***');
  });

  it('saves the books, series and authors apart, and says which part failed', async () => {
    const api = fakeApi([aPost()], { references: aProblem(503, 'unavailable') });
    const { user } = await openPost();

    await user.type(text(), ' More.');
    await user.type(screen.getByLabelText('Books, series and authors'), 'ursula');
    await user.click(await screen.findByRole('button', { name: /Ursula K. Le Guin/ }));
    expect(within(preview()).getByRole('heading', { name: 'Ursula K. Le Guin' })).toBeVisible();
    await user.click(button('Save'));

    expect(await screen.findByRole('alert')).toHaveTextContent('The books, series and authors weren’t saved.');
    expect(api.sent).toEqual([
      ['update', { body: 'Three books. More.' }],
      ['references', [{ kind: 'author', id: 'ursula' }]],
    ]);

    // Only that part is still to save.
    api.sent.length = 0;
    api.refusals.references = undefined;
    await user.click(button('Save'));
    expect(await screen.findByText('Saved.')).toBeVisible();
    expect(api.sent).toEqual([['references', [{ kind: 'author', id: 'ursula' }]]]);
  });

  it('says by the address field that another Post has it, and keeps what was typed', async () => {
    fakeApi([aPost()], { update: aProblem(409, 'conflict') });
    const { user } = await openPost();

    await user.clear(screen.getByLabelText('Address'));
    await user.type(screen.getByLabelText('Address'), 'taken');
    await user.click(button('Save'));

    await waitFor(() => {
      expect(screen.getByLabelText('Address')).toHaveAccessibleDescription(/Another post already has this address/);
    });
    expect(screen.getByLabelText('Address')).toHaveValue('taken');
  });

  it('says by the address field that a published Post keeps its own', async () => {
    fakeApi([aPost()], { update: aProblem(409, 'slug_frozen') });
    const { user } = await openPost();

    await user.type(screen.getByLabelText('Address'), '-later');
    await user.click(button('Save'));

    await waitFor(() => {
      expect(screen.getByLabelText('Address')).toHaveAccessibleDescription(/no longer changes/);
    });
  });

  it('asks for the Poster’s description before sending it', async () => {
    const api = fakeApi([aPost({ images: [{ image_id: 'one', url: IMAGE, confirmed: true }] })]);
    const { user } = await openPost();

    await user.click(screen.getByRole('radio', { name: 'Image 1' }));
    await user.click(button('Save'));
    expect(await screen.findByText('Describe the poster.')).toBeVisible();
    expect(api.sent).toEqual([]);

    await user.type(screen.getByLabelText('Poster description'), 'A stack');
    await user.click(button('Save'));
    expect(await screen.findByText('Saved.')).toBeVisible();
    expect(api.sent).toEqual([['update', { poster: { image_id: 'one', alt: 'A stack' } }]]);
  });

  it('asks for a new description with another Poster, and gives the saved one its own back', async () => {
    const images = ['one', 'two'].map((id) => ({ image_id: id, url: IMAGE, confirmed: true }));
    fakeApi([aPost({ images, poster_image_id: 'one', poster: { url: IMAGE, alt: 'A stack' } })]);
    const { user } = await openPost();

    await user.click(screen.getByRole('radio', { name: 'Image 2' }));
    expect(screen.getByLabelText('Poster description')).toHaveValue('');
    await user.click(screen.getByRole('radio', { name: 'Image 1' }));
    expect(screen.getByLabelText('Poster description')).toHaveValue('A stack');
  });

  it('pastes the text of what comes with a picture of itself', async () => {
    const api = fakeApi([aPost()]);
    await openPost();
    const file = new File(['png'], 'cat.png', { type: 'image/png' });

    fireEvent.paste(text(), { clipboardData: { files: [file], getData: () => 'From a document' } });

    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(api.sent).toEqual([]);
  });

  it('saves before it publishes, then offers to unpublish', async () => {
    const api = fakeApi([aPost()]);
    const { user } = await openPost();

    expect(screen.getByText('The first publish fixes the address and the date for good.')).toBeVisible();
    await user.type(text(), ' More.');
    await user.click(button('Publish'));

    await user.click(await screen.findByRole('button', { name: 'Unpublish' }));
    await screen.findByRole('button', { name: 'Publish' });
    expect(api.sent.map(([what]) => what)).toEqual(['update', 'publish', 'unpublish']);
  });

  it('says by the text that a Post with none cannot be published', async () => {
    fakeApi([aPost({ body: '' })], { publish: aProblem(422, 'post_body_blank') });
    const { user } = await openPost();

    await user.click(button('Publish'));

    await waitFor(() => {
      expect(text()).toHaveAccessibleDescription(/A published blog post needs a text./);
    });
  });

  it('uploads an image and puts it where the cursor was', async () => {
    const api = fakeApi([aPost({ body: 'Look: ' })]);
    const { user } = await openPost();

    text().setSelectionRange(6, 6);
    await user.upload(screen.getByLabelText('Image', { selector: 'input' }), new File(['png'], 'cat.png', { type: 'image/png' }));
    await user.type(screen.getByLabelText('Image description'), 'A cat');
    await user.click(button('Add'));

    await waitFor(() => {
      expect(text()).toHaveValue(`Look: ![A cat](${IMAGE})`);
    });
    expect(api.sent).toEqual([['sign', { content_type: 'image/png', bytes: 3 }]]);
  });

  it('says in the dialog that storage refused the image, and keeps the text', async () => {
    fakeApi([aPost()], { storage: 403 });
    const { user } = await openPost();

    await user.upload(screen.getByLabelText('Image', { selector: 'input' }), new File(['png'], 'cat.png', { type: 'image/png' }));
    await user.click(button('Add'));

    expect(await screen.findByRole('alert')).toHaveTextContent('The image couldn’t be uploaded.');
    await user.click(button('Cancel'));
    expect(text()).toHaveValue('Three books.');
  });

  it('keeps unsaved text in the browser and offers it on the way back', async () => {
    fakeApi([aPost()]);
    const first = await openPost();
    await first.user.type(text(), ' Unsaved.');
    first.unmount();

    const { user } = await openPost();
    expect(text()).toHaveValue('Three books.');
    await user.click(button('Restore it'));

    expect(text()).toHaveValue('Three books. Unsaved.');
    expect(button('Save')).toBeEnabled();
  });

  it('discards the kept text once confirmed', async () => {
    fakeApi([aPost()]);
    const first = await openPost();
    await first.user.type(text(), ' Unsaved.');
    first.unmount();

    const { user } = await openPost();
    await user.click(button('Discard it'));
    await user.click(within(screen.getByRole('alertdialog')).getByRole('button', { name: 'Discard it' }));

    expect(screen.queryByRole('button', { name: 'Restore it' })).not.toBeInTheDocument();
    expect(localStorage.getItem(`shelf.post-draft.${POST_ID}`)).toBeNull();
  });

  it('asks before leaving with unsaved text, saying it is kept', async () => {
    fakeApi([aPost()]);
    const { user, router } = await openPost();

    await user.type(text(), ' Unsaved.');
    fireEvent.click(screen.getByRole('link', { name: 'All posts' }));

    const dialog = await screen.findByRole('alertdialog');
    expect(dialog).toHaveTextContent('This browser keeps a copy you can restore.');
    await user.click(within(dialog).getByRole('button', { name: 'Leave' }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/blog');
    });
    expect(localStorage.getItem(`shelf.post-draft.${POST_ID}`)).toContain('Unsaved.');
  });

  it('deletes the Post once confirmed, without asking about unsaved text', async () => {
    const api = fakeApi([aPost()]);
    const { user, router } = await openPost();

    await user.type(text(), ' Unsaved.');
    await user.click(button('Delete the post'));
    expect(screen.getByRole('alertdialog')).toHaveTextContent('Delete “Winter reads”?');
    await user.click(button('Delete it'));

    await screen.findByText('No post yet.');
    expect(router.state.location.pathname).toBe('/admin/blog');
    expect(api.sent).toEqual([['delete', null]]);
    expect(localStorage.getItem(`shelf.post-draft.${POST_ID}`)).toBeNull();
  });
});

describe('A Post that could not be deleted', () => {
  it('says so no longer once it is published', async () => {
    fakeApi([aPost({ id: POST_ID })]);
    const removalUrl = apiUrl(getDeleteBlogPostUrl(':id'));
    server.use(http.delete(removalUrl, () => problemResponse(aProblem(503, 'unavailable'))));
    const { user } = await openPost();

    await user.click(button('Delete the post'));
    await user.click(button('Delete it'));
    expect(await screen.findByRole('alert')).toBeVisible();
    await user.click(button('Publish'));

    expect(await screen.findByRole('button', { name: 'Unpublish' })).toBeVisible();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});
