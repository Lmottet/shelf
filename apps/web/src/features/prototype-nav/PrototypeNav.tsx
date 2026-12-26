/**
 * PROTOTYPE (wayfinder #309), throwaway: three navigation structures in grey boxes, switchable with
 * `?variant=`, on /prototype/<real path>. The switcher sits at the top so it never covers a bottom bar.
 */
import { useNavigate } from '@tanstack/react-router';

import { useEffect } from 'react';

import { useProto } from './bits';
import { AdminFrame } from './chrome';
import { VariantA } from './VariantA';
import { VariantB } from './VariantB';
import { VariantC } from './VariantC';
import { VariantD } from './VariantD';

const variants = { A: ['Sidebar', VariantA], B: ['Top bar and tabs', VariantB], C: ['List and detail', VariantC], D: ['B + C mix', VariantD] } as const;
const keys = ['A', 'B', 'C', 'D'] as const;

export function PrototypeNav() {
  const { path, parts, search } = useProto();
  const navigate = useNavigate({ from: '/prototype/$' });
  const [name, Variant] = variants[search.variant];
  const set = (change: Partial<typeof search>) => void navigate({ to: '.', params: true, search: { ...search, ...change } });
  const cycle = (step: number) => set({ variant: keys[(keys.indexOf(search.variant) + step + keys.length) % keys.length] });

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).closest('input, textarea, [contenteditable]') || e.altKey) return;
      if (e.key === 'ArrowLeft') cycle(-1);
      if (e.key === 'ArrowRight') cycle(1);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  return (
    <div className='flex h-dvh flex-col bg-neutral-500 text-neutral-900'>
      <div className='flex flex-wrap items-center justify-center gap-2 bg-black p-1.5 text-xs text-white'>
        <button type='button' onClick={() => cycle(-1)}>◀</button>
        <span>{search.variant}: {name}</span>
        <button type='button' onClick={() => cycle(1)}>▶</button>
        <button type='button' className='rounded border border-white px-2' onClick={() => set({ phone: search.phone ? undefined : true })}>{search.phone ? 'Desktop' : 'Phone'}</button>
        <button type='button' className='rounded border border-white px-2' onClick={() => set({ lang: search.lang ? undefined : 'fr' })}>{search.lang ? 'EN' : 'FR'}</button>
        <code className='text-neutral-400'>{path}</code>
      </div>
      <div className={`@container mx-auto flex min-h-0 w-full flex-1 flex-col bg-white ${search.phone ? 'my-2 max-h-[780px] max-w-[390px] rounded-xl border-4 border-black' : ''}`}>
        <div className='flex min-h-0 flex-1 flex-col @container'>
          {parts[0] === 'admin' ? <AdminFrame /> : <Variant />}
        </div>
      </div>
    </div>
  );
}

