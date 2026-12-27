import 'server-only';

import supertokens from 'supertokens-node';

import { ensureSuperTokensInit } from '@/app/config/backend';
import { createStatisticsCache, statisticsSignup } from '@/app/lib/native';

export interface CloudUsersStats {
  totalUsers: number;
  latestSignupAt: string | null;
}

/** Reads the platform-wide signup ledger from the shared SuperTokens core. */
async function loadStats(): Promise<CloudUsersStats> {
  ensureSuperTokensInit();
  const [totalUsers, newest] = await Promise.all([
    supertokens.getUserCount(),
    supertokens.getUsersNewestFirst({ tenantId: 'public', limit: 1 }),
  ]);
  const latest = newest.users[0]?.timeJoined;
  return statisticsSignup(totalUsers, latest, (timestamp) => new Date(timestamp).toISOString());
}

const cache = createStatisticsCache();

/**
 * Keep public pageviews from opening a fresh core connection while retaining a
 * short enough TTL for the latest-signup value to remain useful.
 */
export async function getCachedStats(
  now: number,
  fetcher: () => Promise<CloudUsersStats> = loadStats
): Promise<CloudUsersStats> {
  const entry = cache.get(now);
  if (entry) return entry.stats;
  const stats = await fetcher();
  cache.put(now, { stats });
  return stats;
}

/** Test-only: drop the cached value so the next call re-fetches. */
export function __resetCacheForTest(): void {
  cache.clear();
}
