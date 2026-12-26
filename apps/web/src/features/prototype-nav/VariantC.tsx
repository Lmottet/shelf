/** C, list and detail: opening a book, member or meeting keeps the list beside it. Phone: a full page with only Back. */
import { useRouter } from '@tanstack/react-router';

import { Go, primary, useProto } from './bits';
import { BottomBar, useLibraryTabs, usePlaces, UserMenu } from './chrome';
import { Group, Loans, Meetings, Page, Quotes, Shelf, Wishlist } from './pages';
import { useState } from 'react';

type ListKey = '/library' | '/library/wishlist' | '/library/loans' | '/library/quotes' | '/group' | '/meetings';

export function VariantC() {
  const { t, path, parts } = useProto();
  const places = usePlaces();
  const tabs = useLibraryTabs();
  const isDetail = parts[0] === 'books' || parts[0] === 'libraries' || (parts[0] === 'meetings' && parts.length === 2);
  const isList = tabs.some((tab) => tab.to === path) || path === '/group' || path === '/meetings';
  // The list you came from stays put while you open things from it.
  const [list, setList] = useState<ListKey>(parts[0] === 'meetings' ? '/meetings' : parts[0] === 'libraries' ? '/group' : '/library');
  const target = (isList ? path
    : parts[0] === 'meetings' ? '/meetings'
    : parts[0] === 'libraries' ? '/group'
    : isDetail ? list : '/library') as ListKey;
  if (target !== list) setList(target);
  const router = useRouter();
  const split = isList || isDetail;
  const pane = {
    '/library': <Shelf rows />, '/library/wishlist': <Wishlist rows />, '/library/loans': <Loans />,
    '/library/quotes': <Quotes />, '/group': <Group />, '/meetings': <Meetings />,
  }[list];
  const inLibrary = list.startsWith('/library');
  return (
    <>
      <header className={`items-center gap-2 border-b border-neutral-300 p-2 @3xl:flex ${isDetail ? 'hidden' : 'flex'}`}>
        <strong>shelf</strong>
        <nav className='ml-4 hidden gap-1 @3xl:flex'>
          {places.map((p) => <Go key={p.to} to={p.to} className='rounded px-3 py-1.5' activeClassName='bg-neutral-200 font-semibold'>{p.label}</Go>)}
        </nav>
        <Go to='/library/add' className={`${primary} ml-auto`}>+ {t.add}</Go>
        <UserMenu />
      </header>
      {isDetail && <button type='button' onClick={() => router.history.back()} className='border-b border-neutral-300 p-3 text-left @3xl:hidden'>‹ Back</button>}
      {split ? (
        <div className='flex min-h-0 flex-1'>
          <div className={`w-full flex-col overflow-auto p-3 @3xl:flex @3xl:w-96 @3xl:border-r @3xl:border-neutral-300 ${isDetail ? 'hidden' : 'flex'}`}>
            {inLibrary && (
              <nav className='mb-3 flex shrink-0 gap-1 text-xs'>
                {tabs.map((tab) => <Go key={tab.to} to={tab.to} className={`min-w-0 flex-1 rounded border border-neutral-400 py-1.5 text-center ${list === tab.to ? 'bg-neutral-800 text-white' : ''}`}>{tab.label}</Go>)}
              </nav>
            )}
            {pane}
          </div>
          <main className={`min-w-0 flex-1 overflow-auto p-4 @3xl:block ${isDetail ? 'block' : 'hidden'}`}>
            {isDetail ? <Page /> : <p className='mt-20 text-center text-neutral-400'>Pick something on the left</p>}
          </main>
        </div>
      ) : (
        <main className='flex-1 overflow-auto p-4'><div className='mx-auto max-w-3xl'><Page /></div></main>
      )}
      {!isDetail && <BottomBar />}
    </>
  );
}
