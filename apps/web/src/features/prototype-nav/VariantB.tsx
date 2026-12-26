/** B, top bar: five places across the top, sub-places as tabs in the page. Phone: bottom bar, Add in the header. */
import { Go, primary, useProto } from './bits';
import { BottomBar, useLibraryTabs, usePlaces, UserMenu } from './chrome';
import { Page } from './pages';

export function VariantB() {
  const { t, path } = useProto();
  const places = usePlaces();
  const tabs = useLibraryTabs();
  const current = places.find((p) => (p.to === '/' ? path === '/' : path.startsWith(p.to)));
  const inLibrary = tabs.some((tab) => tab.to === path);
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
        <nav className='flex justify-center gap-1 border-b border-neutral-300 px-2'>
          {tabs.map((tab) => (
            <Go key={tab.to} to={tab.to} className={`border-b-2 px-3 py-2 text-sm ${path === tab.to ? 'border-neutral-800 font-semibold' : 'border-transparent'}`}>{tab.label}</Go>
          ))}
        </nav>
      )}
      <main className='flex-1 overflow-auto p-4'>
        <div className='mx-auto max-w-4xl'><Page /></div>
      </main>
      <BottomBar />
    </>
  );
}
