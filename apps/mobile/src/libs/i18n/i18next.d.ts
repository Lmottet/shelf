import 'i18next';

import type { resources } from '@shelf/shared';

import type { Namespaces } from './registry';

// Typed `t()` keys: a key missing from the French resources, the reference, fails the typecheck.
declare module 'i18next' {
  interface CustomTypeOptions {
    defaultNS: 'home';
    resources: (typeof resources)['fr'] & Namespaces;
  }
}
