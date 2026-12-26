'use server';

import { headers } from 'next/headers';
import supertokens from 'supertokens-node';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { listOrganizations } from '@/app/features/organizations/services/organizationsService';
import {
  directoryLookup,
  directoryOrganizationHits,
  directoryUserHits,
  type DirectoryRequest,
} from '@/app/lib/native';

export interface DirectoryHit {
  id: string;
  kind: 'user' | 'organization';
  title: string;
  href: string;
}

async function searchUsers(request: DirectoryRequest): Promise<DirectoryHit[]> {
  try {
    const { users } = await supertokens.getUsersNewestFirst(request);
    return directoryUserHits(users);
  } catch {
    return [];
  }
}

async function searchOrgs(q: string): Promise<DirectoryHit[]> {
  try {
    const cookie = (await headers()).get('cookie') ?? '';
    const orgs = await listOrganizations({ headers: { cookie } });
    return directoryOrganizationHits(orgs, q);
  } catch {
    // The businesses backend may be unreachable; user hits still return.
    return [];
  }
}

/**
 * Live directory search behind the command palette. Server action = public
 * POST endpoint, so it enforces the full super-admin gate itself and treats
 * the query as untrusted input.
 */
export async function searchDirectoryAction(rawQuery: string): Promise<DirectoryHit[]> {
  ensureSuperTokensInit();
  await requireSuperAdmin();

  const plan = directoryLookup(rawQuery);
  if (!plan) return [];

  const { request, order } = plan;
  const q = request.query.email;
  const searches = { users: searchUsers(request), organizations: searchOrgs(q) };
  const [users, orgs] = await Promise.all([searches[order[0]], searches[order[1]]]);
  return [...users, ...orgs];
}
