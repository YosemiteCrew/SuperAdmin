import { NextResponse } from 'next/server';
import type { NextRequest } from 'next/server';

import { getCachedStats } from '@/app/lib/cloudUsers';
import { statisticsSuccess, statisticsUnavailable } from '@/app/lib/native';
import { rateLimitResponse } from '@/app/lib/rateLimit';
import { getServerTimestamp } from '@/app/lib/serverTime';

export async function GET(request: NextRequest): Promise<NextResponse> {
  const limited = rateLimitResponse(request, 'cloud-users');
  if (limited) return limited;

  try {
    const stats = await getCachedStats(getServerTimestamp());
    return NextResponse.json(stats, statisticsSuccess());
  } catch (error) {
    // Same reasoning as /api/health's `describe()`: log the real error server-side,
    // never let a SuperTokens/network error message reach this unauthenticated response.
    console.error('[cloud-users] failed to load stats', error);
    const [body, init] = statisticsUnavailable();
    return NextResponse.json(body, init);
  }
}
