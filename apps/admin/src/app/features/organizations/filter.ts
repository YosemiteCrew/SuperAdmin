import { countOrganizations, matchingOrganizations, organizationFilter } from '@/app/lib/native';

import type { SuperAdminOrganization } from './types';
import type { VerificationState } from './verification';

export type OrgFilter = VerificationState | 'all';

export function parseOrgFilter(value: string | undefined): OrgFilter {
  return organizationFilter(value ?? '');
}

function directoryEntry(org: SuperAdminOrganization, name = '') {
  return { name, isActive: Boolean(org.isActive), isVerified: Boolean(org.isVerified) };
}

// The native string boundary requires Unicode scalars. Map each non-ASCII UTF-16
// unit to one distinct private-use scalar so even half an emoji stays searchable.
function directoryKey(text: string): string {
  return text
    .toLowerCase()
    .replace(/[\u0080-\uFFFF]/g, (unit) =>
      String.fromCodePoint(0xf0000 + unit.codePointAt(0)! - 0x80)
    );
}

/** Filters businesses by verification state and a case-insensitive name search. */
export function filterOrganizations(
  organizations: SuperAdminOrganization[],
  options: { state?: OrgFilter; search?: string }
): SuperAdminOrganization[] {
  const search = directoryKey((options.search ?? '').trim());
  const rows = organizations.map((org) =>
    directoryEntry(org, search ? directoryKey(org.name) : '')
  );
  const indices = matchingOrganizations(rows, options.state ?? 'all', search);
  return indices.map((index) => organizations[index]);
}

/** Counts businesses per verification state (plus a total under `all`). */
export function organizationCounts(
  organizations: SuperAdminOrganization[]
): Record<OrgFilter, number> {
  return countOrganizations(organizations.map((org) => directoryEntry(org)));
}
