import { NextResponse, type NextRequest } from 'next/server';

import { clientIp } from '@/app/lib/clientIp';
import { rateRejection, rateWindow } from '@/app/lib/native';

type Entry = { count: number; windowStart: number };
const store = new Map<string, Entry>();

let oldest = Infinity;

function evictStale(now: number, retention: number): void {
  oldest = Infinity;
  for (const [key, { windowStart }] of store) {
    if (now - windowStart > retention) store.delete(key);
    else if (windowStart < oldest) oldest = windowStart;
  }
}

export function checkRateLimit(ip: string): {
  allowed: boolean;
  remaining: number;
  resetMs: number;
} {
  const now = Date.now();
  const entry = store.get(ip);
  const { windowStart, count, allowed, remaining, resetMs, sweepMs } = rateWindow(
    now,
    oldest,
    entry?.windowStart,
    entry?.count
  );
  if (sweepMs !== undefined) evictStale(now, sweepMs);
  if (windowStart < oldest) oldest = windowStart;
  store.set(ip, { count, windowStart });
  return { allowed, remaining, resetMs };
}

export function rateLimitResponse(request: NextRequest, bucket: string): NextResponse | null {
  const { allowed, resetMs } = checkRateLimit(`${bucket}:${clientIp(request)}`);
  if (allowed) return null;
  const plan = rateRejection(false, resetMs, Date.now());
  return NextResponse.json(plan.body, {
    status: plan.status,
    headers: { 'Retry-After': String(plan.retrySeconds) },
  });
}

/** Reset the in-process store. Only call this in tests. */
export function __resetForTest(): void {
  store.clear();
  oldest = Infinity;
}
