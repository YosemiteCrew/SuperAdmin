import { businessState } from '@/app/lib/native';

import visuals from './visuals.json';

import type { SuperAdminOrganization } from './types';

export type VerificationState = 'pending' | 'verified' | 'suspended';

/**
 * Derives the super-admin-facing verification state from the raw business flags.
 * Suspension (inactive) takes precedence over verification, since a suspended
 * business should never read as "verified" regardless of its verification flag.
 */
export function verificationState(
  org: Pick<SuperAdminOrganization, 'isVerified' | 'isActive'>
): VerificationState {
  return businessState(Boolean(org.isActive), Boolean(org.isVerified));
}

/**
 * Warm-bone badge tokens per state. Verified reads as completed/success,
 * pending as warn, suspended as danger. All three resolve through theme-aware
 * CSS variables, so the badges follow light and dark unchanged.
 */
export const VERIFICATION_META: Record<VerificationState, { label: string; badgeClass: string }> =
  visuals.verification;
