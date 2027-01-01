import { useState, type ReactNode } from 'react';

import { BookPlus, Moon, ScanBarcode, Sun, Trash2 } from 'lucide-react';

import { NNBSP } from '@shelf/shared';

import { ProxyMascot } from '@/capabilities/proxy-mascot/ProxyMascot';
import { LanguageSwitcher } from '@/components/base/LanguageSwitcher';
import { ErrorAlert } from '@/components/feedback/ErrorAlert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card';
import { Cover } from '@/components/ui/cover';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';

const SWATCHES = [
  ['background', 'bg-background', 'border'],
  ['card', 'bg-card', 'border'],
  ['secondary · muted · accent', 'bg-secondary', ''],
  ['border', 'bg-border', ''],
  ['input', 'bg-input', ''],
  ['foreground', 'bg-foreground', ''],
  ['muted-foreground', 'bg-muted-foreground', ''],
  ['primary', 'bg-primary', ''],
  ['primary-soft', 'bg-primary-soft', ''],
  ['highlight', 'bg-highlight', ''],
  ['highlight-soft', 'bg-highlight-soft', ''],
  ['destructive', 'bg-destructive', ''],
  ['shelf', 'bg-shelf', ''],
] as const;

// Real books, with the long French titles the layouts must survive.
const BOOKS = [
  { title: 'Les Misérables', author: 'Victor Hugo', seed: '9782253096344' },
  { title: `À la recherche du temps perdu${NNBSP}: Du côté de chez Swann`, author: 'Marcel Proust', seed: '9782070754922' },
  { title: "L'Élégance du hérisson", author: 'Muriel Barbery', seed: '9782070391653' },
  { title: 'The Left Hand of Darkness', author: 'Ursula K. Le Guin', seed: '9780441478125' },
  { title: 'Middlemarch', author: 'George Eliot', seed: '9780141439549' },
  { title: 'Vingt mille lieues sous les mers', author: 'Jules Verne', seed: '9782253006329' },
  { title: 'Beloved', author: 'Toni Morrison', seed: '9781400033416' },
  { title: 'Frankenstein', author: 'Mary Shelley', seed: '9780141439471' },
  { title: 'Americanah', author: 'Chimamanda Ngozi Adichie', seed: '9780307455925' },
] as const;

function Section({ title, children }: Readonly<{ title: string; children: ReactNode }>) {
  return (
    <section className='space-y-5 border-t pt-10 first:border-t-0 first:pt-0'>
      <h2 className='font-serif text-2xl font-semibold tracking-tight'>{title}</h2>
      {children}
    </section>
  );
}

function SchemeToggle() {
  const [dark, setDark] = useState(() => document.documentElement.classList.contains('dark'));
  return (
    <Button
      variant='ghost'
      size='icon'
      aria-label={dark ? 'Light mode' : 'Dark mode'}
      onClick={() => {
        document.documentElement.classList.toggle('dark', !dark);
        setDark(!dark);
      }}
    >
      {dark ? <Sun aria-hidden /> : <Moon aria-hidden />}
    </Button>
  );
}

/** Every token and base component of the theme on one page (see DESIGN.md). */
export function Specimen() {
  return (
    <div className='min-h-svh bg-paper'>
      <header className='sticky top-0 z-20 border-b bg-background/90 backdrop-blur-sm'>
        <div className='mx-auto flex h-14 w-full max-w-column items-center gap-2 px-4 sm:px-6'>
          <span className='font-serif text-xl font-semibold'>Hexbound</span>
          <span className='text-sm text-muted-foreground'>Theme specimen</span>
          <div className='ml-auto flex items-center gap-1'>
            <LanguageSwitcher />
            <SchemeToggle />
          </div>
        </div>
      </header>

      <main id='main' className='mx-auto w-full max-w-column space-y-10 px-4 py-10 sm:px-6'>
        <Section title='Type'>
          <div className='space-y-4'>
            <h1 className='text-4xl font-semibold tracking-tight'>Ma bibliothèque</h1>
            <p className='max-w-prose text-base'>
              Playfair Display sets page headings and book titles, nothing else. Inter carries every label, button, form and table. Body text sits at
              16 px with a measure under 75 characters.
            </p>
            <p className='text-sm text-muted-foreground'>Secondary text: muted ink, still 4.5:1 on paper, card and linen.</p>
            <p className='tabular text-sm'>
              Tabular figures line up: <span className='font-medium'>9782070754922 · 1 284 livres · 42 lus</span>
            </p>
            <p className='font-serif text-lg italic'>{`«${NNBSP}Longtemps, je me suis couché de bonne heure.${NNBSP}»`}</p>
          </div>
        </Section>

        <Section title='Colour'>
          <ul className='grid grid-cols-2 gap-3 sm:grid-cols-4 lg:grid-cols-5'>
            {SWATCHES.map(([name, bg, border]) => (
              <li key={name} className='space-y-1.5'>
                <div className={`h-14 rounded-lg ${bg} ${border ? 'border' : ''}`} />
                <p className='text-xs text-muted-foreground'>{name}</p>
              </li>
            ))}
          </ul>
        </Section>

        <Section title='Buttons'>
          <div className='flex flex-wrap items-center gap-3'>
            <Button>
              <BookPlus aria-hidden /> Add to library
            </Button>
            <Button variant='highlight'>
              <ScanBarcode aria-hidden /> Scan an ISBN
            </Button>
            <Button variant='secondary'>Secondary</Button>
            <Button variant='outline'>Outline</Button>
            <Button variant='ghost'>Ghost</Button>
            <Button variant='link'>Link</Button>
            <Button variant='destructive'>
              <Trash2 aria-hidden /> Remove
            </Button>
            <Button disabled>Disabled</Button>
          </div>
          <div className='flex flex-wrap items-center gap-3'>
            <Button size='xs'>Extra small</Button>
            <Button size='sm'>Small</Button>
            <Button>Default</Button>
            <Button size='lg'>Large</Button>
            <Button size='icon' variant='outline' aria-label='Scan an ISBN'>
              <ScanBarcode aria-hidden />
            </Button>
          </div>
        </Section>

        <Section title='Forms'>
          <div className='grid max-w-xl gap-5 sm:grid-cols-2'>
            <div className='grid gap-2'>
              <Label htmlFor='s-isbn'>ISBN</Label>
              <Input id='s-isbn' inputMode='numeric' placeholder='978…' className='tabular' />
            </div>
            <div className='grid gap-2'>
              <Label htmlFor='s-name'>Display name</Label>
              <Input id='s-name' defaultValue='Maren' />
            </div>
            <div className='grid gap-2'>
              <Label htmlFor='s-bad'>ISBN (invalid)</Label>
              <Input id='s-bad' aria-invalid aria-describedby='s-bad-error' defaultValue='9780306406158' className='tabular' />
              <p id='s-bad-error' className='text-sm text-destructive'>
                This ISBN's check digit is wrong. Check the number on the back cover.
              </p>
            </div>
            <div className='grid gap-2'>
              <Label htmlFor='s-off'>Disabled</Label>
              <Input id='s-off' disabled defaultValue='Read only' />
            </div>
          </div>
          <div className='max-w-xl'>
            <ErrorAlert>The book lookup is unavailable right now. Try again in a minute, or add the book by hand.</ErrorAlert>
          </div>
        </Section>

        <Section title='Badges'>
          <div className='flex flex-wrap items-center gap-2'>
            <Badge>Fantasy</Badge>
            <Badge>Slow burn</Badge>
            <Badge variant='primary'>Reading</Badge>
            <Badge variant='primary'>Owned</Badge>
            <Badge variant='highlight'>Wishlist</Badge>
            <Badge variant='outline'>Ebook</Badge>
            <Badge variant='outline'>Audio</Badge>
            <Badge variant='solid'>Admin</Badge>
            <Badge variant='destructive'>Stopped</Badge>
          </div>
        </Section>

        <Section title='Covers'>
          <p className='max-w-prose text-sm text-muted-foreground'>
            A missing cover is the normal case: each book gets a stable tone from its ISBN, and a broken URL falls back to the same placeholder.
          </p>
          <div>
            <div className='flex items-end gap-4 overflow-x-auto px-3 pt-4 pb-0'>
              {BOOKS.slice(0, 7).map((book) => (
                <Cover key={book.seed} {...book} />
              ))}
              <Cover title='Broken cover URL' author='Falls back' seed='broken' src='https://covers.invalid/none.jpg' />
            </div>
            <div aria-hidden className='h-3 rounded-[3px] bg-linear-to-b from-shelf to-shelf-edge shadow-md' />
          </div>
          <div className='flex flex-wrap items-end gap-4'>
            <Cover size='xs' {...BOOKS[0]} />
            <Cover size='sm' {...BOOKS[1]} />
            <Cover size='sm' {...BOOKS[4]} />
            <Cover size='md' {...BOOKS[2]} />
            <Cover size='md' {...BOOKS[8]} />
            <Cover size='lg' {...BOOKS[1]} />
          </div>
        </Section>

        <Section title='Cards'>
          <div className='grid gap-4 md:grid-cols-2'>
            <Card>
              <CardContent className='flex gap-4'>
                <Cover size='sm' {...BOOKS[1]} />
                <div className='min-w-0 space-y-1.5'>
                  <h3 className='font-serif text-lg leading-snug font-semibold'>{BOOKS[1].title}</h3>
                  <p className='text-sm text-muted-foreground'>{BOOKS[1].author}</p>
                  <div className='flex flex-wrap gap-1.5 pt-1'>
                    <Badge variant='primary'>Reading</Badge>
                    <Badge variant='outline'>Poche</Badge>
                    <Badge>Classique</Badge>
                  </div>
                </div>
              </CardContent>
            </Card>
            <Card>
              <CardHeader>
                <CardTitle>Lookup found nothing</CardTitle>
                <CardDescription>No match for 9791090636071. Add the book by hand, or try the lookup again.</CardDescription>
                <CardAction>
                  <Badge variant='highlight'>Not found</Badge>
                </CardAction>
              </CardHeader>
              <CardFooter>
                <Button size='sm'>Add by hand</Button>
                <Button size='sm' variant='ghost'>
                  Try again
                </Button>
              </CardFooter>
            </Card>
          </div>
        </Section>

        <Section title='Mascot'>
          <p className='max-w-prose text-sm text-muted-foreground'>
            Proxy looks at the pointer, blinks slowly when it reaches him and lifts his head when clicked. With reduced motion he keeps still.
          </p>
          <div className='flex flex-wrap items-end gap-20 px-12 pt-6'>
            <ProxyMascot className='w-72' />
            <ProxyMascot small className='w-28' />
          </div>
        </Section>
      </main>
    </div>
  );
}
