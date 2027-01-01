import { setupServer } from 'msw/node';

import { quietMembers, quietTags } from './admin-pages';
import { quietClubs } from './clubs';
import { quietHome } from './home';
import { quietLoansAndQuotes } from './loans';
import { quietBook, quietGroup, quietMeeting } from './member-pages';
import { quietSessions } from './sessions';
import { quietSittings } from './sittings';

/**
 * The fake API for every test. Declare what a test needs with `server.use(...)` and the builders in
 * `./api`. Home, where many tests pass, is answered with nothing to show unless a test says more,
 * and so are the one book, the one Meeting, the group, the Loans and the Quotes that tests going through every member page open, and the
 * Profile's Sessions, and the Catalogue's Tags and waiting Suggestions, and the members and Invitations of Admin Members.
 */
export const server = setupServer(
  ...quietMeeting(),
  ...quietHome(),
  ...quietBook(),
  ...quietLoansAndQuotes(),
  ...quietGroup(),
  ...quietSessions(),
  ...quietSittings(),
  ...quietTags(),
  ...quietClubs(),
  ...quietMembers(),
);
