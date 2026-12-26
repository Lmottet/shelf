/** PROTOTYPE page bodies, shared by the variants: the frames around them are what differ. */
import { useState } from 'react';

import { BookRow, Box, button, Cover, field, Go, Grid, primary, useProto } from './bits';
import { bookById, books, meetings, memberById, members } from './data';

export function Home() {
  const [saved, setSaved] = useState<Record<string, string>>({});
  const next = meetings[0];
  return (
    <div className='space-y-4'>
      <Box title='You are reading'>
        {books.filter((b) => b.status === 'reading').map((book) => (
          <div key={book.id} className='flex flex-wrap items-center gap-3 py-2'>
            <div className='min-w-48 flex-1'><BookRow book={book} note={saved[book.id] ? `page ${saved[book.id]}, today` : 'page 112 of 320'} /></div>
            <form className='flex gap-2' onSubmit={(e) => { e.preventDefault(); const page = String(new FormData(e.currentTarget).get('page') ?? ''); if (page) setSaved({ ...saved, [book.id]: page }); e.currentTarget.reset(); }}>
              <input className={`${field} w-20`} placeholder='page' name='page' inputMode='numeric' />
              <button type='submit' className={button}>Save</button>
              <button type='button' className={button}>Finished</button>
            </form>
          </div>
        ))}
      </Box>
      <div className='flex flex-wrap gap-4 text-sm'>
        <Go to='/stats' className='underline'>7 of 20 books this year</Go>
        <Go to='/stats' className='underline'>5 days in a row</Go>
      </div>
      <Box title='Next meeting'>
        <Go to={`/meetings/${next.id}`} className='block underline'>{next.title}, {next.when}</Go>
        <p className='text-sm text-neutral-500'>{next.going} going · you have not answered</p>
      </Box>
    </div>
  );
}

export function Shelf({ rows }: { rows?: boolean }) {
  const [filter, setFilter] = useState<'all' | 'borrowed'>('all');
  const list = books.filter((b) => (filter === 'all' ? b.mine === 'owned' || b.mine === 'borrowed' : b.mine === 'borrowed'));
  return (
    <div className='space-y-3'>
      <input className={field} placeholder='Search my books' />
      <div className='flex gap-2'>
        {(['all', 'borrowed'] as const).map((f) => (
          <button key={f} type='button' className={f === filter ? primary : button} onClick={() => setFilter(f)}>{f === 'all' ? 'All' : 'Borrowed'}</button>
        ))}
      </div>
      {rows ? list.map((b) => <BookRow key={b.id} book={b} />) : <Grid list={list} />}
    </div>
  );
}

export function Wishlist({ rows }: { rows?: boolean }) {
  const list = books.filter((b) => b.mine === 'wishlist');
  return rows ? <div>{list.map((b) => <BookRow key={b.id} book={b} />)}</div> : <Grid list={list} />;
}

export function Loans() {
  return (
    <div className='space-y-4'>
      <Box title='Lent'>
        <BookRow book={bookById('5')} note='lent to Marc' />
        <BookRow book={bookById('7')} note='lent to Camille' />
      </Box>
      <Box title='Borrowed'><BookRow book={bookById('2')} note='borrowed from Inès' /></Box>
    </div>
  );
}

export function Quotes() {
  return (
    <div className='space-y-3'>
      {['1', '3', '8'].map((id) => (
        <Box key={id}>
          <p className='mb-2 italic'>“A line worth keeping, long enough to wrap onto a second line on a phone.”</p>
          <BookRow book={bookById(id)} />
        </Box>
      ))}
    </div>
  );
}

export function Add() {
  const [isbn, setIsbn] = useState('');
  const [found, setFound] = useState(false);
  const [added, setAdded] = useState('');
  const book = bookById('17');
  const add = (as: string) => { setAdded(`${book.title} ${as}`); setFound(false); setIsbn(''); };
  return (
    <div className='max-w-lg space-y-3'>
      <form className='flex gap-2' onSubmit={(e) => { e.preventDefault(); setFound(true); setAdded(''); }}>
        <input className={field} placeholder='ISBN (type anything)' value={isbn} onChange={(e) => setIsbn(e.target.value)} />
        <button type='submit' className={primary}>Find</button>
      </form>
      {found && (
        <Box>
          <BookRow book={book} />
          <div className='mt-2 flex flex-wrap gap-2'>
            <button type='button' className={primary} onClick={() => add('added')}>I own it</button>
            <button type='button' className={button} onClick={() => add('is on your wishlist')}>Wishlist</button>
            <button type='button' className={button} onClick={() => add('added as borrowed')}>Borrowed</button>
          </div>
        </Box>
      )}
      {added && <p className='text-sm'>{added}. <Go to={`/books/${book.id}`} className='underline'>Open it</Go></p>}
      <p className='text-sm underline'>No ISBN? Add it by hand</p>
    </div>
  );
}

export function BookPage({ id }: { id: string }) {
  const { search } = useProto();
  const book = bookById(id);
  const owners = members.filter((m) => m.has.includes(book.id));
  return (
    <div className='space-y-4'>
      <div className='flex gap-4'>
        <Cover book={book} />
        <div>
          <h1 className='text-xl font-semibold'>{book.title}</h1>
          <p className='text-neutral-500'>{book.author}</p>
          <p className='text-sm text-neutral-500'>2019 · 320 pages</p>
        </div>
      </div>
      <Box title='Your copy'>
        {book.mine ? (
          <div className='space-y-2 text-sm'>
            <p>{book.mine} · {book.status ?? 'not started'}</p>
            <div className='flex flex-wrap gap-2'>
              <button type='button' className={primary}>{book.status === 'reading' ? 'Finished' : 'Start'}</button>
              <button type='button' className={button}>Lend</button>
              <button type='button' className={button}>Tags</button>
              <button type='button' className={button}>Note</button>
            </div>
          </div>
        ) : (
          <div className='flex flex-wrap gap-2'>
            <button type='button' className={primary}>I own it</button>
            <button type='button' className={button}>Wishlist</button>
            <button type='button' className={button}>Borrowed</button>
          </div>
        )}
      </Box>
      <Box title='In the group'>
        {owners.length === 0 && <p className='text-sm text-neutral-500'>Nobody else has it.</p>}
        {owners.map((m) => (
          <div key={m.id} className='py-1'>
            <Go to={`/books/${book.id}`} withWho={m.id} className='underline'>{m.name}</Go>
            {search.with === m.id && (
              <div className='mt-1 rounded bg-neutral-100 p-2 text-sm'>
                <p>★★★★ · loved · “A line they kept.”</p>
                <Go to={`/libraries/${m.id}`} className='underline'>{m.name}’s books</Go>
              </div>
            )}
          </div>
        ))}
      </Box>
    </div>
  );
}

export function Group() {
  const [query, setQuery] = useState('');
  const hits = query ? books.filter((b) => b.title.toLowerCase().includes(query.toLowerCase())) : [];
  return (
    <div className='space-y-4'>
      <input className={field} placeholder='Who has…?' value={query} onChange={(e) => setQuery(e.target.value)} />
      {hits.map((b) => <BookRow key={b.id} book={b} note={members.filter((m) => m.has.includes(b.id)).map((m) => m.name).join(', ') || 'nobody yet'} />)}
      <Box title='Reading now'>
        {members.filter((m) => m.reading.length > 0).map((m) => (
          <div key={m.id} className='py-1'>
            <Go to={`/libraries/${m.id}`} className='font-medium underline'>{m.name}</Go>
            {m.reading.map((id) => <BookRow key={id} book={bookById(id)} />)}
          </div>
        ))}
      </Box>
      <Box title='Libraries'>
        <div className='flex flex-wrap gap-2'>{members.map((m) => <Go key={m.id} to={`/libraries/${m.id}`} className={button}>{m.name}</Go>)}</div>
      </Box>
    </div>
  );
}

export function Member({ id }: { id: string }) {
  const member = memberById(id);
  return (
    <div className='space-y-4'>
      <h1 className='text-xl font-semibold'>{member.name}’s books</h1>
      <Grid list={member.has.map(bookById)} />
      <Box title='Stats and Badges'><div className='h-20 rounded bg-neutral-100' /></Box>
    </div>
  );
}

export function Meetings() {
  return (
    <div className='space-y-3'>
      {meetings.map((m, i) => (
        <Go key={m.id} to={`/meetings/${m.id}`} className='block rounded border border-neutral-300 p-3' activeClassName='bg-neutral-200'>
          <span className='block font-medium'>{m.title}</span>
          <span className='block text-sm text-neutral-500'>{i === 2 ? 'past · ' : ''}{m.when} · {m.going} going</span>
        </Go>
      ))}
    </div>
  );
}

export function Meeting({ id }: { id: string }) {
  const meeting = meetings.find((m) => m.id === id) ?? meetings[0];
  const [answer, setAnswer] = useState('');
  return (
    <div className='space-y-4'>
      <h1 className='text-xl font-semibold'>{meeting.title}</h1>
      <p>{meeting.when} · {meeting.where}</p>
      <div className='flex gap-2'>{['Going', 'Maybe', 'Not going'].map((a) => <button key={a} type='button' className={a === answer ? primary : button} onClick={() => setAnswer(a)}>{a}</button>)}</div>
      <Box title='The book'><BookRow book={bookById(meeting.book)} /></Box>
      <Box title={`${meeting.going} going`}><p className='text-sm'>Camille, Marc, Inès, Théo…</p></Box>
    </div>
  );
}

export function Stats() {
  return (
    <div className='space-y-4'>
      <Box title='Reading goal'><div className='h-3 rounded bg-neutral-200'><div className='h-3 w-1/3 rounded bg-neutral-600' /></div><p className='mt-1 text-sm'>7 of 20 books</p></Box>
      <Box title='Days in a row'><p className='text-sm'>5</p></Box>
      <Box title='Badges'><div className='flex gap-2'>{[1, 2, 3, 4].map((n) => <div key={n} className='size-12 rounded-full bg-neutral-200' />)}</div></Box>
      <Box title='Books per month'><div className='flex h-28 items-end gap-2'>{[40, 70, 20, 90, 55, 30].map((h) => <div key={h} className='w-6 bg-neutral-300' style={{ height: `${h}%` }} />)}</div></Box>
    </div>
  );
}

export function Profile() {
  return (
    <div className='max-w-lg space-y-3'>
      <Box title='Name'><input className={field} defaultValue='Lio' /></Box>
      <Box title='Language'><button type='button' className={button}>Français / English</button></Box>
      <Box title='Sharing'><label className='flex gap-2 text-sm'><input type='checkbox' defaultChecked /> The group can see my books</label></Box>
      <Box title='Sessions and Discord'><p className='text-sm text-neutral-500'>…</p></Box>
      <Go to='/admin/meetings' className={button}>Admin mode</Go>
    </div>
  );
}

export function Stub({ title }: { title: string }) {
  return <Box title={title}><div className='h-40 rounded bg-neutral-100' /></Box>;
}

export function Page() {
  const { parts } = useProto();
  const [first, second] = parts;
  switch (first) {
    case undefined: return <Home />;
    case 'library':
      if (second === 'wishlist') return <Wishlist />;
      if (second === 'loans') return <Loans />;
      if (second === 'quotes') return <Quotes />;
      if (second === 'add') return <Add />;
      return <Shelf />;
    case 'books': return <BookPage id={second ?? '1'} />;
    case 'group': return <Group />;
    case 'libraries': return <Member id={second ?? 'camille'} />;
    case 'meetings': return second ? <Meeting id={second} /> : <Meetings />;
    case 'stats': return <Stats />;
    case 'profile': return <Profile />;
    default: return <Stub title={parts.join(' / ')} />;
  }
}
