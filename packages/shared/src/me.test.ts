import { describe, expect, it } from 'vitest';

import type { Me } from '@shelf/contract/model';

import { ApiError, displayNameRefusal, isAdmin, isDisplayNameMissing, isDisplayNameTaken, nameToShow, validateDisplayName } from './index';
import examples from './rule-examples.json';

const problem = (status: number, code: string) => new ApiError({ kind: 'problem', status, code, title: 'x', detail: 'x', requestId: 'req-1' });
const me = (fields: Partial<Me>): Me => ({ id: 'u1', email: 'ada@example.com', role: 'member', language: 'fr', organiser: false, ...fields });

describe('validateDisplayName', () => {
  it.each(examples.displayName.accepted)('accepts $input as the API does', ({ input, value }) => {
    expect(validateDisplayName(input)).toEqual({ ok: true, value });
  });

  it.each(examples.displayName.refused)('refuses $input as the API does ($reason)', ({ input, reason }) => {
    expect(validateDisplayName(input)).toEqual({ ok: false, reason });
  });
});

describe('isDisplayNameTaken', () => {
  it('recognises the 409 conflict that PATCH /me answers for a taken name', () => {
    expect(isDisplayNameTaken(problem(409, 'conflict'))).toBe(true);
  });

  it('is false for other errors', () => {
    expect(isDisplayNameTaken(problem(422, 'validation'))).toBe(false);
    expect(isDisplayNameTaken(new ApiError({ kind: 'network', cause: undefined }))).toBe(false);
    expect(isDisplayNameTaken(new Error('conflict'))).toBe(false);
  });
});

describe('displayNameRefusal', () => {
  it('shows a taken name on the field', () => {
    expect(displayNameRefusal(problem(409, 'conflict'))).toEqual({ reason: 'taken' });
  });

  it('passes any other error on, for its own message', () => {
    const error = problem(429, 'rate_limited');
    expect(displayNameRefusal(error)).toEqual({ error });
  });
});

describe('Me helpers', () => {
  it('a User without a display name needs one, whether the API sends null or leaves it out', () => {
    expect(isDisplayNameMissing(me({ display_name: null }))).toBe(true);
    expect(isDisplayNameMissing(me({}))).toBe(true);
    expect(isDisplayNameMissing(me({ display_name: 'Ada' }))).toBe(false);
  });

  it('only the admin role is Admin', () => {
    expect(isAdmin(me({ role: 'admin' }))).toBe(true);
    expect(isAdmin(me({ role: 'member' }))).toBe(false);
  });
});

describe('nameToShow', () => {
  it('is the display name once the User has one', () => {
    expect(nameToShow(me({ display_name: 'Countess', google_name: 'Ada Lovelace' }))).toBe('Countess');
  });

  it('is the Google name while the User has no display name yet', () => {
    expect(nameToShow(me({ display_name: null, google_name: 'Ada Lovelace' }))).toBe('Ada Lovelace');
  });

  it('is the email when Google gave no name either', () => {
    expect(nameToShow(me({ display_name: null, google_name: null }))).toBe('ada@example.com');
  });
});
