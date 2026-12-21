import { describe, expect, it } from 'vitest';

import type { Me } from '@shelf/contract/model';

import {
  ApiError,
  DISPLAY_NAME_MAX_LENGTH,
  displayNameRefusal,
  isAdmin,
  isDisplayNameMissing,
  isDisplayNameTaken,
  nameToShow,
  validateDisplayName,
} from './index';

const problem = (status: number, code: string) => new ApiError({ kind: 'problem', status, code, title: 'x', detail: 'x', requestId: 'req-1' });
const me = (fields: Partial<Me>): Me => ({ id: 'u1', email: 'ada@example.com', role: 'member', ...fields });

describe('validateDisplayName', () => {
  it('accepts a name and returns it trimmed, as the API stores it', () => {
    expect(validateDisplayName('  Ada Lovelace ')).toEqual({ ok: true, value: 'Ada Lovelace' });
  });

  it('matches the API limit of 40 characters', () => {
    expect(DISPLAY_NAME_MAX_LENGTH).toBe(40);
  });

  it('accepts exactly 40 characters and refuses 41', () => {
    expect(validateDisplayName('a'.repeat(40))).toEqual({ ok: true, value: 'a'.repeat(40) });
    expect(validateDisplayName('a'.repeat(41))).toEqual({ ok: false, reason: 'too_long' });
  });

  it('counts characters, not UTF-16 units, like the API', () => {
    // Each emoji is one character but two UTF-16 units: 40 of them is 80 units.
    expect(validateDisplayName('📚'.repeat(40))).toEqual({ ok: true, value: '📚'.repeat(40) });
    expect(validateDisplayName('📚'.repeat(41))).toEqual({ ok: false, reason: 'too_long' });
  });

  it('measures the length after trimming', () => {
    expect(validateDisplayName(`  ${'a'.repeat(40)}  `)).toEqual({ ok: true, value: 'a'.repeat(40) });
  });

  it('trims the same characters as the API (U+0085 is white space, U+FEFF is not)', () => {
    expect(validateDisplayName('Ada\u{85}')).toEqual({ ok: true, value: 'Ada' });
    expect(validateDisplayName('\u{FEFF}Ada')).toEqual({ ok: true, value: '\u{FEFF}Ada' });
  });

  it.each(['', ' '.repeat(3), '\t\n'])('refuses an empty name (%j)', (input) => {
    expect(validateDisplayName(input)).toEqual({ ok: false, reason: 'empty' });
  });

  it.each(['Ada\0', 'A\nda', 'Ada\u{7F}', 'A\u{85}da'])('refuses control characters (%j)', (input) => {
    expect(validateDisplayName(input)).toEqual({ ok: false, reason: 'control_characters' });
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
