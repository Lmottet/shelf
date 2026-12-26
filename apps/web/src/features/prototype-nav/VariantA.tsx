/** A, sidebar: every sub-place is visible at once. Phone: bottom bar, floating Add, rows in the library. */
import { Go, useProto } from './bits';
import { BottomBar, useLibraryTabs, usePlaces, UserMenu } from './chrome';
import { Page } from './pages';

export function VariantA() {
  const { t, path } = useProto();
  const places = usePlaces();
  const tabs = useLibraryTabs();
  const current = places.find((p) => (p.to === '/' ? path === '/' : path.startsWith(p.to)));
  return (
    <div className='flex min-h-0 flex-1 flex-col @3xl:flex-row'>
      <aside className='hidden w-56 shrink-0 flex-col gap-1 border-r border-neutral-300 p-3 @3xl:flex'>
        <strong className='px-2'>shelf</strong>
        <Go to='/library/add' className='my-2 rounded bg-neutral-800 px-3 py-2 text-center text-white'>+ {t.add}</Go>
        {places.map((p) => (
          <div key={p.to}>
            <Go to={p.to} className='block rounded px-2 py-1.5' activeClassName='font-semibold'>{p.label}</Go>
            {p.to === '/library' && (
              <div className='ml-3 border-l border-neutral-300 pl-2 text-sm'>
                {tabs.map((tab) => (
                  <Go key={tab.to} to={tab.to} className={`block rounded px-2 py-1 ${path === tab.to ? 'bg-neutral-200 font-semibold' : ''}`}>{tab.label}</Go>
                ))}
              </div>
            )}
          </div>
        ))}
        <div className='mt-auto'><UserMenu up /></div>
      </aside>
      <header className='flex items-center justify-between border-b border-neutral-300 p-2 @3xl:hidden'>
        <strong>{current?.label ?? 'shelf'}</strong>
        <UserMenu />
      </header>
      <div className='relative flex min-h-0 flex-1 flex-col'>
        <main className='flex-1 overflow-auto p-4 pb-20 @3xl:pb-4'>
          <div className='mx-auto max-w-4xl space-y-4'>
            {path === '/library' && (
              <div className='divide-y divide-neutral-300 rounded border border-neutral-300 @3xl:hidden'>
                {tabs.slice(1).map((tab) => <Go key={tab.to} to={tab.to} className='flex justify-between p-3'>{tab.label}<span>›</span></Go>)}
              </div>
            )}
            {tabs.slice(1).some((tab) => tab.to === path) && <Go to='/library' className='block text-sm underline @3xl:hidden'>‹ {t.library}</Go>}
            <Page />
          </div>
        </main>
        <Go to='/library/add' className='absolute right-4 bottom-4 rounded-full bg-neutral-800 px-5 py-3 text-white @3xl:hidden'>+ {t.add}</Go>
      </div>
      <BottomBar />
    </div>
  );
}
