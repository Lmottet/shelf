import { NNBSP, type TranslationsOf } from '@shelf/shared';

/** The question asked before unsaved changes are left (namespace `unsavedChanges`). */
export const fr = {
  title: `Quitter sans enregistrer${NNBSP}?`,
  warning: 'Tes changements seront perdus.',
  stay: 'Rester',
  leave: 'Quitter',
} as const;

export const en = {
  title: 'Leave without saving?',
  warning: 'Your changes will be lost.',
  stay: 'Stay',
  leave: 'Leave',
} as const satisfies TranslationsOf<typeof fr>;
