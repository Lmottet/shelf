/** PROTOTYPE fake data. */
export interface Book {
  id: string;
  title: string;
  author: string;
  cover: boolean;
  mine?: 'owned' | 'borrowed' | 'wishlist';
  status?: 'reading' | 'finished' | 'stopped';
}

const raw: [string, string, Book['mine']?, Book['status']?, boolean?][] = [
  ['The Salt Orchard', 'N. Varro', 'owned', 'reading'],
  ['A Map of Quiet Rivers', 'I. Delmas', 'borrowed', 'reading'],
  ['The Lantern Keeper', 'O. Brandt', 'owned', 'finished'],
  ['Nine Winters', 'S. Okafor', 'owned', 'finished', false],
  ['Paper Harbour', 'L. Marchetti', 'owned'],
  ['The Glass Beekeeper', 'R. Ilves', 'owned', 'stopped'],
  ['Under the Fig Tree', 'M. Haddad', 'owned'],
  ['North of the Weir', 'T. Aalto', 'owned', 'finished'],
  ['The Clockmaker’s Niece', 'E. Fournier', 'owned', undefined, false],
  ['Salt and Ash', 'N. Varro', 'owned'],
  ['A Field of Small Lights', 'P. Nandakumar', 'owned', 'finished'],
  ['The Long Ferry', 'O. Brandt', 'borrowed', 'finished'],
  ['Cartographer of Sleep', 'J. Weiss', 'owned'],
  ['Winter Garden', 'S. Okafor', 'wishlist'],
  ['The Ninth Bell', 'R. Ilves', 'wishlist', undefined, false],
  ['Harbour Lights', 'L. Marchetti', 'wishlist'],
  ['The Weight of Snow', 'K. Sato'],
  ['Orchard Road', 'M. Haddad'],
];

export const books: Book[] = raw.map(([title, author, mine, status, cover], index) => ({
  id: String(index + 1),
  title,
  author,
  mine,
  status,
  cover: cover ?? true,
}));

export const members = [
  { id: 'camille', name: 'Camille', reading: ['17', '3'], has: ['1', '3', '5', '12', '17', '18'] },
  { id: 'marc', name: 'Marc', reading: ['18'], has: ['2', '3', '7', '10', '18'] },
  { id: 'ines', name: 'Inès', reading: ['13'], has: ['1', '4', '8', '13', '17'] },
  { id: 'theo', name: 'Théo', reading: ['6'], has: ['6', '9', '11', '14'] },
  { id: 'sofia', name: 'Sofia', reading: [], has: ['1', '2', '16', '18'] },
];

export const meetings = [
  { id: 'm1', title: 'The Salt Orchard', when: 'Thu 14 January, 19:30', where: 'Camille’s place', book: '1', going: 6 },
  { id: 'm2', title: 'Short stories evening', when: 'Thu 11 February, 19:30', where: 'Café du Port', book: '12', going: 2 },
  { id: 'm0', title: 'The Lantern Keeper', when: 'Thu 10 December, 19:30', where: 'Marc’s place', book: '3', going: 7 },
];

export const bookById = (id: string) => books.find((book) => book.id === id) ?? books[0];
export const memberById = (id: string) => members.find((member) => member.id === id) ?? members[0];
