import { describe, expect, it } from 'vitest';

import type { Me } from '@shelf/contract';

import { languageToShow } from './language';

const ADA: Me = {
  id: '0b8f7a3e-5d1c-4c1e-9a55-3f0e2c1d4b6a',
  email: 'ada@example.com',
  display_name: 'Ada',
  role: 'member',
  language: 'fr',
  organiser: false,
};

describe('the language the app speaks', () => {
  it.each([
    ['fr', 'fr'],
    ['en', 'en'],
    ['de', 'en'],
    [null, 'en'],
  ])('is the phone’s when signed out (%s: %s)', (phone, shown) => {
    expect(languageToShow(undefined, phone)).toBe(shown);
  });

  it('is still the phone’s until the User has a display name, although Me says French', () => {
    expect(languageToShow({ ...ADA, display_name: null }, 'en')).toBe('en');
  });

  it.each(['fr', 'en', 'de'])('is then Me’s, whatever the phone’s (%s)', (phone) => {
    expect(languageToShow(ADA, phone)).toBe('fr');
    expect(languageToShow({ ...ADA, language: 'en' }, phone)).toBe('en');
  });
});
