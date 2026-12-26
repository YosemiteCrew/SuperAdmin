import 'server-only';
import type { NextRequest } from 'next/server';

import { requestAddress } from '@/app/lib/native';

/**
 * The caller's address, for rate-limit bucketing.
 *
 * `X-Forwarded-For` is a list that each hop APPENDS to, and the client controls
 * what is already in it when the request arrives. CloudFront - which fronts this
 * deployment - appends the viewer address rather than replacing what it was
 * given, so a request that arrives carrying `X-Forwarded-For: 203.0.113.9`
 * reaches the origin as `203.0.113.9, <real viewer address>`.
 *
 * That is why this reads the RIGHTMOST entry. Reading the leftmost - which both
 * call sites used to do - selects the one value the caller fully controls, so
 * rotating the header per request mints a fresh rate-limit bucket every time and
 * the limit never engages. The rightmost entry is the one the trusted proxy
 * wrote.
 *
 * Shared by the intake guard and the auth route deliberately. They previously
 * held byte-identical copies of the wrong version, which is precisely how one
 * gets fixed and its twin is left behind.
 */
export function clientIp(request: NextRequest): string {
  return requestAddress(
    (name) => request.headers.get(name),
    (value, start, end) => value.slice(start, end)
  );
}
