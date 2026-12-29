// The Worker on `www.`: it only sends to the bare domain, which the Session cookie needs.
//
// A Worker of its own, without a cache: the other one's cache is not keyed by host, so it could
// answer this redirect on the bare domain, which would loop.

import { commonHeaders } from '../libs/page-headers.ts';

export default {
  fetch(request: Request): Response {
    const { pathname, search } = new URL(request.url);
    return new Response(null, { status: 301, headers: { ...commonHeaders, location: `https://hexbound.page${pathname}${search}` } });
  },
};
