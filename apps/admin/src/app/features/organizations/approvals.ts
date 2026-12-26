import { approvalOrder, businessWait } from '@/app/lib/native';

import { filterOrganizations } from './filter';
import type { SuperAdminOrganization } from './types';

/**
 * Businesses waiting for a verification decision, the longest-waiting first.
 * Approval is a decision about a business, never about a person: accounts sign
 * in without one, and a business stays hidden from pet parents until verified.
 */
export function approvalQueue(organizations: SuperAdminOrganization[]): SuperAdminOrganization[] {
  const pending = filterOrganizations(organizations, { state: 'pending' });
  const order = approvalOrder(pending.map((org) => Date.parse(org.createdAt)));
  return order.map((index) => pending[index]);
}

export function waitingLabel(createdAt: string, now: number): string {
  return businessWait(Date.parse(createdAt), now);
}
