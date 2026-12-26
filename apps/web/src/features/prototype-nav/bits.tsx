/** PROTOTYPE grey boxes and the link that keeps the variant. */
import { Link, useParams, useSearch } from '@tanstack/react-router';

import type { ReactNode } from 'react';

import type { Book } from './data';

export const useProto = () => {
  const { _splat } = useParams({ from: '/prototype/$' });
  const search = useSearch({ from: '/prototype/$' });
  const path = `/${_splat ?? ''}`.replace(/\/$/, '') || '/';
  const words = search.lang === 'fr' ? fr : en;
  return { path, parts: path.split('/').filter(Boolean), search, t: words };
};

export const isUnder = (path: string, to: string): boolean =>
  to === '/' ? path === '/' : path === to || path.startsWith(`${to}/`) || (to === '/group' && path.startsWith('/libraries/'));

const en = {
  home: 'Home', library: 'My library', group: 'The group', club: 'Book club', stats: 'Stats', add: 'Add',
  books: 'Books', wishlist: 'Wishlist', loans: 'Loans', quotes: 'Quotes', profile: 'Profile', blog: 'Blog',
  signOut: 'Sign out', meetings: 'Meetings', catalogue: 'Catalogue', members: 'Members', discord: 'Discord', leave: 'Leave',
};
const fr: typeof en = {
  home: 'Accueil', library: 'Ma bibliothèque', group: 'Le groupe', club: 'Club de lecture', stats: 'Stats', add: 'Ajouter',
  books: 'Livres', wishlist: 'Liste d’envies', loans: 'Prêts', quotes: 'Citations', profile: 'Profil', blog: 'Blog',
  signOut: 'Se déconnecter', meetings: 'Rencontres', catalogue: 'Catalogue', members: 'Membres', discord: 'Discord', leave: 'Quitter',
};

export function Go({ to, withWho, className, activeClassName, children }: {
  to: string; withWho?: string; className?: string; activeClassName?: string; children: ReactNode;
}) {
  const { path, search } = useProto();
  const active = isUnder(path, to);
  return (
    <Link
      to='/prototype/$'
      params={{ _splat: to.slice(1) }}
      search={{ ...search, with: withWho }}
      className={`${className ?? ''} ${active ? (activeClassName ?? '') : ''}`}
    >
      {children}
    </Link>
  );
}

export const button = 'inline-block shrink-0 rounded border border-neutral-500 bg-white px-3 py-1.5 text-sm';
export const primary = 'inline-block shrink-0 rounded bg-neutral-800 px-3 py-1.5 text-sm text-white';
export const field = 'w-full rounded border border-neutral-400 bg-white px-3 py-2 text-sm';

export function Cover({ book, small }: { book: Book; small?: boolean }) {
  return (
    <div className={`${small ? 'h-14 w-10' : 'h-36 w-24'} shrink-0 rounded-sm ${book.cover ? 'bg-neutral-300' : 'border-2 border-dashed border-neutral-300'} flex items-center justify-center p-1 text-center text-[9px] text-neutral-600`}>
      {book.cover ? '' : book.title}
    </div>
  );
}

export function BookRow({ book, note }: { book: Book; note?: string }) {
  return (
    <Go to={`/books/${book.id}`} className='flex items-center gap-3 rounded p-2 hover:bg-neutral-100' activeClassName='bg-neutral-200'>
      <Cover book={book} small />
      <span className='min-w-0'>
        <span className='block truncate font-medium'>{book.title}</span>
        <span className='block truncate text-sm text-neutral-500'>{note ?? book.author}</span>
      </span>
    </Go>
  );
}

export function Grid({ list }: { list: Book[] }) {
  return (
    <div className='grid grid-cols-[repeat(auto-fill,minmax(6rem,1fr))] gap-4'>
      {list.map((book) => (
        <Go key={book.id} to={`/books/${book.id}`} className='block'>
          <Cover book={book} />
          <span className='mt-1 line-clamp-2 block text-xs'>{book.title}</span>
        </Go>
      ))}
    </div>
  );
}

export function Box({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className='rounded border border-neutral-300 p-3'>
      {title && <h2 className='mb-2 font-semibold'>{title}</h2>}
      {children}
    </section>
  );
}
