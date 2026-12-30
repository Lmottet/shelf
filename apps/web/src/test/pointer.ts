import { vi } from 'vitest';

/** The device's primary pointer: a phone's is coarse, a laptop's fine. */
export function stubPointer(kind: 'coarse' | 'fine') {
  vi.stubGlobal('matchMedia', (query: string) => Object.assign(new EventTarget(), { matches: kind === 'coarse' && query === '(pointer: coarse)' }));
}
