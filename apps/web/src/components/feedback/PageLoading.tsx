import { Loading } from './Loading';

/** Shown while a route loads; a first call can wait about a minute for the API to wake. */
export function PageLoading() {
  return <Loading className='min-h-svh' />;
}
