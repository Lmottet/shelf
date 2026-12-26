/** PROTOTYPE pieces every variant needs: the five places, the user menu, Admin mode's frame. */
import { useState } from 'react';

import { button, Go, useProto } from './bits';
import { Page } from './pages';

export const usePlaces = () => {
  const { t } = useProto();
  return [
    { to: '/', label: t.home },
    { to: '/library', label: t.library },
    { to: '/group', label: t.group },
    { to: '/meetings', label: t.club },
    { to: '/stats', label: t.stats },
  ];
};

export const useLibraryTabs = () => {
  const { t } = useProto();
  return [
    { to: '/library', label: t.books },
    { to: '/library/wishlist', label: t.wishlist },
    { to: '/library/loans', label: t.loans },
    { to: '/library/quotes', label: t.quotes },
  ];
};

export function UserMenu({ up }: { up?: boolean }) {
  const { t, path } = useProto();
  const [open, setOpen] = useState<string>();
  return (
    <div className='relative'>
      <button type='button' className='size-8 rounded-full bg-neutral-300 text-sm' onClick={() => setOpen(open === path ? undefined : path)}>L</button>
      {open === path && (
        <div className={`absolute z-10 w-40 rounded border border-neutral-400 bg-white p-1 text-sm ${up ? 'bottom-10 left-0' : 'top-10 right-0'}`}>
          <Go to='/profile' className='block p-2'>{t.profile}</Go>
          <Go to='/blog' className='block p-2'>{t.blog}</Go>
          <span className='block p-2'>{t.signOut}</span>
        </div>
      )}
    </div>
  );
}

export function BottomBar() {
  const places = usePlaces();
  return (
    <nav className='flex border-t border-neutral-300 @3xl:hidden'>
      {places.map((p) => (
        <Go key={p.to} to={p.to} className='flex min-w-0 flex-1 flex-col items-center gap-1 px-0.5 py-2 text-center text-[10px] leading-tight' activeClassName='bg-neutral-200 font-semibold'>
          <span className='size-5 rounded bg-neutral-400' />
          {p.label}
        </Go>
      ))}
    </nav>
  );
}

export function AdminFrame() {
  const { t } = useProto();
  const nav = [
    { to: '/admin/meetings', label: t.meetings },
    { to: '/admin/blog', label: t.blog },
    { to: '/admin/catalogue', label: t.catalogue },
    { to: '/admin/members', label: t.members },
    { to: '/admin/discord', label: t.discord },
  ];
  return (
    <>
      <header className='flex flex-wrap items-center gap-1 border-b-4 border-neutral-800 p-2 text-sm'>
        <strong className='mr-2'>Admin</strong>
        {nav.map((n) => <Go key={n.to} to={n.to} className='rounded px-2 py-1' activeClassName='bg-neutral-200 font-semibold'>{n.label}</Go>)}
        <Go to='/profile' className={`${button} ml-auto`}>{t.leave}</Go>
      </header>
      <main className='flex-1 overflow-auto p-4'><Page /></main>
    </>
  );
}
