'use server';

import { revalidatePath } from 'next/cache';
import { randomUUID } from 'node:crypto';
import { prisma } from '@superadmin/database';

import { requireSuperAdmin } from '@/app/config/backend';
import { serverEnv } from '@/app/config/env.server';
import { recordAuditEvent } from '@/app/features/audit/store';
import { signAPToken } from '@/app/features/ap/sign';
import { TOKEN_TTL_SECONDS } from '@/app/features/ap/types';
import {
  licenseInput,
  licenseIssuePlan,
  licenseKeyError,
  licenseRevocation,
  licenseRevoked,
} from '@/app/lib/native';

export type IssueResult = { ok: true; token: string } | { ok: false; error: string };

/**
 * Issues a signed RS256 ActivityPub license JWT for `orgId` and persists it.
 * Returns the raw JWT string on success so it can be displayed once to the caller.
 */
export async function issueLicenseTokenAction(formData: FormData): Promise<IssueResult> {
  const { userId: callerId } = await requireSuperAdmin();

  const org = formData.get('orgId');
  const host = formData.get('instanceDomain');
  const tier = formData.get('tier');
  const input = licenseInput(typeof org === 'string' ? org.trim() : '', host, tier);
  if (!input.ok) return input;

  const privateKey = serverEnv.apSigningKey;
  if (!privateKey) return licenseKeyError();

  const now = Date.now();
  const id = randomUUID();
  const keyId = serverEnv.apSigningKeyId;
  const { claims, issuedAt, completion } = licenseIssuePlan(
    now,
    TOKEN_TTL_SECONDS,
    input,
    id,
    keyId
  );
  const jwt = signAPToken(claims, privateKey);

  await prisma.aPLicenseToken.create({
    data: {
      id,
      orgId: claims.orgId,
      instanceDomain: claims.instanceDomain,
      token: jwt,
      keyId,
      tier: input.tier,
      issuedAt: new Date(issuedAt),
      expiresAt: new Date(claims.exp * 1000),
    },
  });

  await recordAuditEvent({
    action: completion.action,
    actorId: callerId,
    targetType: completion.targetType,
    targetId: id,
    targetLabel: `${input.instanceDomain} (${input.orgId})`,
  });

  revalidatePath(completion.path);

  return { ok: true, token: jwt };
}

/**
 * Revokes an active AP license token by setting `revokedAt` and `revokedBy`.
 * The revocation is reflected in GET /ap/revoked.json on the next request.
 */
export async function revokeLicenseTokenAction(formData: FormData): Promise<void> {
  const { userId: callerId } = await requireSuperAdmin();

  const where = licenseRevocation(formData.get('tokenId'));
  if (!where) return;
  const tokenId = where.id;

  const [revokedToken] = await prisma.aPLicenseToken.updateManyAndReturn({
    where,
    data: { revokedAt: new Date(), revokedBy: callerId },
  });
  const completion = licenseRevoked(Boolean(revokedToken));
  if (!completion) return;

  await recordAuditEvent({
    action: completion.action,
    actorId: callerId,
    targetType: completion.targetType,
    targetId: tokenId,
    targetLabel: `${revokedToken.instanceDomain} (${revokedToken.orgId})`,
  });

  revalidatePath(completion.path);
}
