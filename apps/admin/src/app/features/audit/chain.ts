import 'server-only';
import { createHash } from 'node:crypto';

import { auditChainStatus } from '@/app/lib/native';

import type { AuditChainStatus, AuditEvent, StoredAuditEvent } from './types';

// Server-only: this module uses node:crypto, so it must never be reachable from
// a client bundle. Only the server-side audit store (store.ts) imports it —
// keep it out of any module a client component pulls in (e.g. csv.ts).

/** prevHash used for the first event in a chain (no predecessor). */
export const GENESIS_HASH = '0'.repeat(64);

/**
 * Deterministic serialisation of the fields that define an event, in a fixed
 * order, so the same event always hashes to the same value. An array (not an
 * object) avoids any key-ordering ambiguity; a missing label is normalised to
 * null so it cannot collide with an empty-string label.
 */
export function canonicalAuditEvent(event: AuditEvent): string {
  return JSON.stringify([
    event.id,
    event.at,
    event.action,
    event.actorId,
    event.actorEmail,
    event.targetType,
    event.targetId,
    event.targetLabel ?? null,
  ]);
}

/** SHA-256 hex digest linking an event to the hash of the previous one. */
export function hashAuditEvent(prevHash: string, event: AuditEvent): string {
  return createHash('sha256')
    .update(`${prevHash}\n${canonicalAuditEvent(event)}`)
    .digest('hex');
}

/**
 * Verifies the hash chain over a newest-first log. Walks from the newest event,
 * checking each event's own hash and its link to the next-older event. Two
 * boundaries are legitimately tolerated: the oldest chained entry whose
 * predecessor was evicted by the cap (no older event), and a pre-chain legacy
 * tail (older entries with no `hash`) — but ONLY below an event that genuinely
 * links back to GENESIS. An interior edit (recomputed hash mismatch), a deletion
 * (broken link), or a stripped `hash` used to truncate verification at the head
 * or mid-chain all surface as `ok: false`. Because the chain is unkeyed, a
 * metadata writer can still recompute a fully consistent chain after editing;
 * this is tamper-evident, not tamper-proof.
 */
export function verifyChain(events: StoredAuditEvent[]): AuditChainStatus {
  const total = events.length;
  let current!: StoredAuditEvent;
  let older: StoredAuditEvent;
  let prevHash: string;
  const checks = {
    inBounds: (index: number) => index < events.length,
    hasHash(index: number) {
      current = events[index];
      return typeof current.hash === 'string';
    },
    anyHash: () => events.some((event) => typeof event.hash === 'string'),
    contentMatches() {
      prevHash = current.prevHash ?? GENESIS_HASH;
      return hashAuditEvent(prevHash, current) === current.hash;
    },
    hasOlder(index: number) {
      older = events[index];
      return Boolean(older);
    },
    olderHasHash: () => typeof older.hash === 'string',
    genesis: () => prevHash === GENESIS_HASH,
    linkMatches: () => prevHash === older.hash,
  };
  const { length, reason } = auditChainStatus((check, index) => checks[check](index));
  if (reason !== undefined) {
    return { ok: false, length, total, brokenAtId: current.id, reason };
  }
  return { ok: true, length, total };
}
