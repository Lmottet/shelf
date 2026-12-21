// The few fetch types @shelf/contract's signatures name, declared here so that this package's
// tsconfig can leave the DOM lib out (ADR 0002: a DOM type must fail the build). They match
// lib.dom's shapes for the members used; browsers and React Native both provide them at runtime.
// Only tsconfig.json includes this file: nothing in src imports or references it, so apps that
// load lib.dom never see a second declaration.

type HeadersInit = [string, string][] | Record<string, string> | Headers;
type RequestCredentials = 'include' | 'omit' | 'same-origin';

interface Headers {
  append(name: string, value: string): void;
  delete(name: string): void;
  get(name: string): string | null;
  has(name: string): boolean;
  set(name: string, value: string): void;
  entries(): IterableIterator<[string, string]>;
  [Symbol.iterator](): IterableIterator<[string, string]>;
}
declare const Headers: {
  prototype: Headers;
  new (init?: HeadersInit): Headers;
};

interface AbortSignal {
  readonly aborted: boolean;
  readonly reason: unknown;
  throwIfAborted(): void;
}

interface RequestInit {
  body?: unknown;
  credentials?: RequestCredentials;
  headers?: HeadersInit;
  method?: string;
  signal?: AbortSignal | null;
}
