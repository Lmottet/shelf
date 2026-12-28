import 'i18next';

import type { resources } from './index';

// Typed `t()` keys: a key missing from the French resources, the reference, fails the typecheck.
declare module 'i18next' {
  interface CustomTypeOptions {
    defaultNS: 'home';
    resources: (typeof resources)['fr'];
  }
}
