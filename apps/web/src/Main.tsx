import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import '@/lib/api'; // validates the environment and configures the API client before anything renders

import { App } from '@/components/App';
import { followColorScheme } from '@/lib/color-scheme';
import { createI18n } from '@/lib/i18n';
import { createQueryClient } from '@/lib/query-client';
import { createAppRouter } from '@/lib/router';

import './index.css';

followColorScheme();

const queryClient = createQueryClient();
const i18n = createI18n();
const router = createAppRouter({ queryClient, i18n });

const root = document.querySelector('#app');
if (!root) throw new Error('index.html has no #app element');

createRoot(root).render(
  <StrictMode>
    <App router={router} queryClient={queryClient} i18n={i18n} />
  </StrictMode>,
);
