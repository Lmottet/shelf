/**
 * D, the mix: a list page is full width, as in B; opening a book or a meeting puts that list beside it,
 * as in C. Phone: a full page with Back, keeping the header's Add and the bottom bar.
 */
import { useRouter } from '@tanstack/react-router';

import { useState } from 'react';

import { BookRow, Go, isUnder, primary, useProto } from './bits';
import { BottomBar, useLibraryTabs, usePlaces, UserMenu } from './chrome';
import { bookById, memberById } from './data';
import { Group, Loans, Meetings, Page, Quotes, Shelf, Wishlist } from './pages';

function ListPane({ list }: { list: string }) {
  const [, first, second] = list.split('/');
  if (first === 'libraries') return <>{memberById(second).has.map((id) => <BookRow key={id} book={bookById(id)} />)}</>;
  if (first === 'group') return <Group />;
  if (first === 'meetings') return <Meetings />;
  if (second === 'wishlist') return <Wishlist rows />;
  if (second === 'loans') return <Loans />;
  if (second === 'quotes') return <Quotes />;
  return <Shelf rows />;
}

export function VariantD() {
  const { t, path, parts } = useProto();
  const router = useRouter();
  const places = usePlaces();
  const tabs = useLibraryTabs();
  const isDetail = parts[0] === 'books' || (parts[0] === 'meetings' && parts.length === 2);
  const isList = tabs.some((tab) => tab.to === path) || path === '/group' || path === '/meetings' || parts[0] === 'libraries';
  // The list you opened something from. Anywhere else forgets it, so Home → book has no side list.
  const [list, setList] = useState<string>();
  const target = isList ? path : isDetail ? list : undefined;
  if (target !== list) setList(target);
  const beside = isDetail ? target : undefined;
  const current = places.find((p) => isUnder(path, p.to));
  const inLibrary = tabs.some((tab) => tab.to === (beside ?? path));
  return (
    <>
      <header className='flex items-center gap-2 border-b border-neutral-300 p-2'>
        <strong className='hidden @3xl:inline'>shelf</strong>
        <strong className='@3xl:hidden'>{current?.label ?? 'shelf'}</strong>
        <nav className='ml-4 hidden gap-1 @3xl:flex'>
          {places.map((p) => <Go key={p.to} to={p.to} className='rounded px-3 py-1.5' activeClassName='bg-neutral-200 font-semibold'>{p.label}</Go>)}
        </nav>
        <Go to='/library/add' className={`${primary} ml-auto`}>+ {t.add}</Go>
        <UserMenu />
      </header>
      {inLibrary && (
        <nav className={`justify-center gap-1 border-b border-neutral-300 px-2 @3xl:flex ${isDetail ? 'hidden' : 'flex'}`}>
          {tabs.map((tab) => (
            <Go key={tab.to} to={tab.to} className={`border-b-2 px-3 py-2 text-sm ${(beside ?? path) === tab.to ? 'border-neutral-800 font-semibold' : 'border-transparent'}`}>{tab.label}</Go>
          ))}
        </nav>
      )}
      <div className='flex min-h-0 flex-1'>
        {beside && (
          <div className='hidden w-80 shrink-0 overflow-auto border-r border-neutral-300 p-3 @3xl:block'>
            <Go to={beside} className='sticky -top-3 z-10 -mt-3 mb-2 block bg-white py-3 text-sm underline'>‹ Full view</Go>
            <ListPane list={beside} />
          </div>
        )}
        <main className='min-w-0 flex-1 overflow-auto p-4'>
          <div className='mx-auto max-w-4xl space-y-3'>
            {isDetail && <button type='button' onClick={() => router.history.back()} className='text-sm underline @3xl:hidden'>‹ Back</button>}
            <Page />
          </div>
        </main>
      </div>
      <BottomBar />
    </>
  );
}
