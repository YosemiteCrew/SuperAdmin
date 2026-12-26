import 'server-only';
import { prisma } from '@superadmin/database';
import { serverEnv } from '@/app/config/env.server';
import { licenseAccess, licenseLookup } from '@/app/lib/native';
import type { APTokenClaims } from './types';
import { verifyAPToken, readBearerToken } from './verify';

export type AuthOutcome =
  { ok: true; claims: APTokenClaims } | { ok: false; status: 401 | 503; error: string };

/**
 * The single entry point every license-token-authenticated endpoint must use.
 *
 * Signature verification alone is not enough: a token stays cryptographically
 * valid for its full 90-day life after a super-admin revokes it, so the
 * revocation row is the authoritative check and is done here rather than left
 * to each caller. Returns a discriminated result instead of throwing so routes
 * answer with a uniform 401 and never leak which check failed.
 */
export async function authenticateLicenseToken(authorization: string | null): Promise<AuthOutcome> {
  const privateKey = serverEnv.apSigningKey;
  let token: string | null = null;
  const verified: { claims: APTokenClaims | undefined } = { claims: undefined };
  const plan = licenseLookup(Boolean(privateKey), {
    bearer() {
      token = readBearerToken(authorization);
      return Boolean(token);
    },
    verify() {
      if (!token || !privateKey) return false;
      try {
        verified.claims = verifyAPToken(token, privateKey, serverEnv.apSigningKeyId);
        return Boolean(verified.claims);
      } catch {
        return false;
      }
    },
  });
  if (plan.kind === 'deny') return { ok: false, status: plan.status, error: plan.error };
  const { claims } = verified;
  if (plan.kind !== 'lookup' || !claims) throw new Error('Unexpected license lookup decision');

  const row = await prisma.aPLicenseToken.findUnique({
    where: { id: lookupId(claims.jti) },
    select: { orgId: true, instanceDomain: true, revokedAt: true },
  });

  const result = licenseAccess(Boolean(row), {
    unrevoked: () => row?.revokedAt === null,
    organization: () => matches(row?.orgId, claims.orgId),
    domain: () => matches(row?.instanceDomain, claims.instanceDomain),
  });
  if (result.kind === 'deny') return { ok: false, status: result.status, error: result.error };
  if (result.kind !== 'accept' || !row) throw new Error('Unexpected license access decision');
  return { ok: true, claims };
}

function lookupId(id: string): string {
  if (typeof id !== 'string' || !id) throw new Error('Missing license identifier');
  return id;
}

function matches(stored: string | undefined, signed: string): boolean {
  return typeof signed === 'string' && signed.length > 0 && stored === signed;
}
