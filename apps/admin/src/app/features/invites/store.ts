import 'server-only';
import { createHash, timingSafeEqual } from 'node:crypto';

import { prisma } from '@superadmin/database';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

import {
  invitationClaim,
  invitationCreate,
  invitationHasRows,
  invitationIsLegacy,
  invitationLegacyRow,
  invitationMatch,
  invitationPolicy,
  invitationQuery,
  invitationRecord,
  invitationRelease,
  invitationRevoke,
} from '@/app/lib/native';

import type { InviteRecord } from './types';

const policy = invitationPolicy();
export const INVITE_TTL_MS = policy.ttlMs;

type InviteRow = {
  id: string;
  token: string;
  email: string;
  createdBy: string;
  createdByEmail: string;
  createdAt: Date;
  expiresAt: Date;
  usedAt: Date | null;
  usedBy: string | null;
  usedByEmail: string | null;
  revokedAt: Date | null;
  revokedBy: string | null;
};

function generateId(): string {
  if (globalThis.crypto?.randomUUID) return globalThis.crypto.randomUUID();
  const bytes = new Uint8Array(16);
  globalThis.crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

function toInviteRecord(row: InviteRow): InviteRecord {
  return invitationRecord((key) => row[key], {
    createdAt: () => row.createdAt.getTime(),
    expiresAt: () => row.expiresAt.getTime(),
    usedAt: () => row.usedAt!.getTime(),
    revokedAt: () => row.revokedAt!.getTime(),
  });
}

/**
 * One-time import of invites that still live only in the legacy UserMetadata
 * JSON array, into the `Invite` table. Idempotent and safe under concurrency:
 * `createMany` + `skipDuplicates` means a row already imported (same id) is
 * skipped rather than duplicated or overwritten, and the marker upsert is a
 * no-op the second time it runs. Mirrors the OrgNote/OrgNoteImport pattern
 * one-for-one; invites were never partitioned by org, so the marker is a
 * single fixed row instead of one per key.
 */
async function importLegacyInvites(): Promise<void> {
  if (
    await prisma.inviteImport.findUnique({ where: { id: policy.marker }, select: { id: true } })
  ) {
    return;
  }

  const { metadata } = await UserMetadataNode.getUserMetadata(policy.storeId);
  const raw = metadata[policy.key];
  const legacy = Array.isArray(raw) ? raw.filter(invitationIsLegacy) : [];

  if (invitationHasRows(legacy.length)) {
    await prisma.invite.createMany({
      data: legacy.map((inv) => invitationLegacyRow(inv, (ms) => new Date(ms))),
      skipDuplicates: policy.skipDuplicates,
    });
  }

  await prisma.inviteImport.upsert({
    where: { id: policy.marker },
    create: { id: policy.marker },
    update: {},
  });
}

export async function getInvites(): Promise<InviteRecord[]> {
  await importLegacyInvites();
  const rows = await prisma.invite.findMany(invitationQuery(false));
  return rows.map(toInviteRecord);
}

/**
 * Constant-time token equality. `===` on strings returns at the first differing
 * byte, which leaks how much of a candidate token was correct. Hashing first
 * gives both sides a fixed 32-byte length (timingSafeEqual throws on a length
 * mismatch, and comparing raw tokens would leak length anyway), then the compare
 * itself is constant-time.
 */
function tokenMatches(candidate: string, stored: string): boolean {
  const a = createHash('sha256').update(candidate).digest();
  const b = createHash('sha256').update(stored).digest();
  return timingSafeEqual(a, b);
}

export async function getInviteByToken(token: string): Promise<InviteRecord | null> {
  await importLegacyInvites();
  const rows = await prisma.invite.findMany();
  const match = invitationMatch(rows, (row) => tokenMatches(token, row.token));
  return match ? toInviteRecord(match) : null;
}

/** Deletes every invite past the retention limit. */
async function pruneInvitesBeyondCap(tx: {
  invite: Pick<typeof prisma.invite, 'findMany' | 'deleteMany'>;
}): Promise<void> {
  const stale = await tx.invite.findMany(invitationQuery(true));
  if (invitationHasRows(stale.length)) {
    await tx.invite.deleteMany({ where: { id: { in: stale.map(({ id }) => id) } } });
  }
}

export async function createInvite(params: {
  email: string;
  createdBy: string;
  createdByEmail: string;
}): Promise<InviteRecord> {
  await importLegacyInvites();
  const row = await prisma.$transaction(async (tx) => {
    // Serialize create + retention as one operation. Without the lock, two
    // creates can both observe no stale tail and commit 51 rows.
    await tx.$executeRaw`SELECT pg_advisory_xact_lock(${policy.lockId})`;
    const now = Date.now();
    const created = await tx.invite.create({
      data: invitationCreate(
        now,
        generateId,
        (key) => params[key],
        (ms) => new Date(ms)
      ),
    });

    // After the create, so the new invite counts towards the cap.
    await pruneInvitesBeyondCap(tx);
    return created;
  });

  return toInviteRecord(row);
}

/**
 * Marks a pending invite used and reports whether its status changed.
 */
export async function markInviteUsed(params: {
  token: string;
  usedBy: string;
  usedByEmail: string;
}): Promise<boolean> {
  await importLegacyInvites();
  const result = await prisma.invite.updateMany(
    invitationClaim(
      (key) => params[key],
      () => new Date()
    )
  );
  return invitationHasRows(result.count);
}

/**
 * Returns an invite to pending when the account that marked it used did not
 * receive the role, so the same link can be tried again.
 */
export async function releaseInvite(params: { token: string; usedBy: string }): Promise<boolean> {
  await importLegacyInvites();
  const result = await prisma.invite.updateMany(invitationRelease((key) => params[key]));
  return invitationHasRows(result.count);
}

export async function revokeInvite(params: {
  inviteId: string;
  revokedBy: string;
}): Promise<boolean> {
  await importLegacyInvites();
  const result = await prisma.invite.updateMany(
    invitationRevoke(
      (key) => params[key],
      () => new Date()
    )
  );
  return invitationHasRows(result.count);
}
