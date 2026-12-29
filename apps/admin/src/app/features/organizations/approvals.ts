import { approvalWait, pendingOrganizations } from '@/app/lib/native';

import type { SuperAdminOrganization } from './types';

/**
 * Businesses waiting for a verification decision, the longest-waiting first.
 * Approval is a decision about a business, never about a person: accounts sign
 * in without one, and a business stays hidden from pet parents until verified.
 */
export function approvalQueue(organizations: SuperAdminOrganization[]): SuperAdminOrganization[] {
  return pendingOrganizations(organizations, Date);
}

export function waitingLabel(createdAt: string, now: number): string {
  return approvalWait(createdAt, now, Date);
}
