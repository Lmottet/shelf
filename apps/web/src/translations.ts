/** Every folder's strings, registered before i18next is set up: a new `i18n/` needs no import anywhere. */
import.meta.glob('./{capabilities,components,features}/**/i18n/index.ts', { eager: true });
