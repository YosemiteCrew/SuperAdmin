import { countOrganizations, matchingOrganizations, organizationFilter } from '@/app/lib/native';

import type { SuperAdminOrganization } from './types';
import type { VerificationState } from './verification';

export type OrgFilter = VerificationState | 'all';

export function parseOrgFilter(value: string | undefined): OrgFilter {
  return organizationFilter(value ?? '');
}

function directoryEntry({ name, isActive, isVerified }: SuperAdminOrganization) {
  return { name, isActive: Boolean(isActive), isVerified: Boolean(isVerified) };
}

/** Filters businesses by verification state and a case-insensitive name search. */
export function filterOrganizations(
  organizations: SuperAdminOrganization[],
  options: { state?: OrgFilter; search?: string }
): SuperAdminOrganization[] {
  const indices = matchingOrganizations(
    organizations.map(directoryEntry),
    options.state ?? 'all',
    options.search ?? ''
  );
  return indices.map((index) => organizations[index]);
}

/** Counts businesses per verification state (plus a total under `all`). */
export function organizationCounts(
  organizations: SuperAdminOrganization[]
): Record<OrgFilter, number> {
  return countOrganizations(organizations.map(directoryEntry));
}
