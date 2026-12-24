import { describe, expect, it } from 'vitest';

import { PUSH_CHANNELS } from './club';
import examples from './rule-examples.json';

describe('PUSH_CHANNELS', () => {
  it('names the channels the API puts in its pushes', () => {
    expect(PUSH_CHANNELS).toEqual(examples.pushChannels);
  });
});
