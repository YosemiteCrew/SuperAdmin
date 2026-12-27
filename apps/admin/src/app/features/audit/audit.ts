import {
  auditHistory,
  auditHistoryLimit,
  auditResolvers,
  presentAuditEvent,
  validAuditEvent,
} from '@/app/lib/native';
import { describeContactRequestStatus } from '../contact/labels';
import { describeDataRequestStatus, describeDataRequestType } from '../dataRequests/types';
import labels from './labels.json';
import { AUDIT_TARGET_TYPES } from './types';
import type { AuditAction, AuditEvent, AuditEventInput } from './types';

/** How many events the audit screen renders at once (most-recent-first). */
export const AUDIT_LOG_LIMIT = auditHistoryLimit();

export type AuditSeverity = 'info' | 'warning' | 'danger';

/**
 * Severity in words, for the readers the coloured dot never reached: assistive
 * technology, and anyone who cannot separate grey, amber and red. One map, so
 * the table and the timeline cannot drift into saying different things about
 * the same event.
 */
export const AUDIT_SEVERITY_LABELS: Readonly<Record<AuditSeverity, string>> = labels.severities;

type ActionDisplay = Record<AuditAction, { label: string; severity: AuditSeverity }>;

function hasKnownSeverities(
  actions: Record<AuditAction, { label: string; severity: string }>
): actions is ActionDisplay {
  return Object.values(actions).every(
    ({ severity }) => severity === 'info' || severity === 'warning' || severity === 'danger'
  );
}

const actions = labels.actions satisfies Record<
  Exclude<keyof typeof labels.actions, AuditAction>,
  never
>;
if (!hasKnownSeverities(actions)) throw new Error('Unknown audit severity');

/** Display metadata per action: a short verb-phrase label and a severity. */
export const AUDIT_META: ActionDisplay = actions;

// Both derived from the declarations above rather than hand-listed, so a new
// action or target kind is registered for readback by construction. A kind the
// reader does not know is dropped from the display path and fails the integrity
// check (see verifyAuditChain), which is why these must never be maintained as a
// second, separate list.
const KNOWN_ACTIONS = new Set<string>(Object.keys(AUDIT_META));
const KNOWN_TARGET_TYPES = new Set<string>(AUDIT_TARGET_TYPES);

function generateId(): string {
  const cryptoApi = globalThis.crypto;
  if (cryptoApi?.randomUUID) return cryptoApi.randomUUID();
  // CSPRNG fallback (no Math.random) — the id is only a render/dedup key, but
  // using getRandomValues keeps it collision-resistant and avoids weak-PRNG use.
  const bytes = new Uint8Array(8);
  cryptoApi.getRandomValues(bytes);
  const rand = Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
  return `${Date.now().toString(36)}-${rand}`;
}

/** Builds a complete event from caller input, filling id + timestamp. */
export function buildAuditEvent(
  input: AuditEventInput,
  opts?: { id?: string; at?: number }
): AuditEvent {
  return {
    id: opts?.id ?? generateId(),
    at: opts?.at ?? Date.now(),
    action: input.action,
    actorId: input.actorId,
    actorEmail: input.actorEmail,
    targetType: input.targetType,
    targetId: input.targetId,
    ...(input.targetLabel ? { targetLabel: input.targetLabel } : {}),
  };
}

/** Prepends the newest event and trims the log to `limit` entries. */
export function prependCapped<T>(log: T[], event: T, limit: number = AUDIT_LOG_LIMIT): T[] {
  const previous = [...log];
  const [include, retained] = auditHistory(previous.length, +limit);
  if (!include) return [];
  previous.length = retained;
  previous.unshift(event);
  return previous;
}

/** Type guard for events read back from untrusted stored JSON. */
export function isValidAuditEvent(value: unknown): value is AuditEvent {
  const e = value as AuditEvent;
  return validAuditEvent(value === null ? 'null' : typeof value, (key, expected) => {
    if (expected === 'known' && key === 'action') return KNOWN_ACTIONS.has(e.action);
    if (expected === 'known' && key === 'targetType') return KNOWN_TARGET_TYPES.has(e.targetType);
    return typeof e[key] === expected;
  });
}

const resolvers = {
  contact: describeContactRequestStatus,
  status: describeDataRequestStatus,
  request: describeDataRequestType,
};

const TARGET_LABEL_RESOLVERS: Partial<Record<AuditAction, (raw: string) => string>> =
  Object.fromEntries(auditResolvers().map(([action, kind]) => [action, resolvers[kind]]));

function present(event: AuditEvent, describe: boolean): string {
  let label: string | undefined;
  let raw: string | undefined;
  let target: string | undefined;
  let prefix = '';
  presentAuditEvent(describe, (step) => {
    switch (step) {
      case 'label':
        label = AUDIT_META[event.action]?.label;
        return label != null;
      case 'action':
        label = event.action;
        break;
      case 'prefix':
        prefix = `${label} `;
        break;
      case 'trim':
        raw = event.targetLabel?.trim();
        return Boolean(raw);
      case 'targetId':
        raw = event.targetId;
        break;
      case 'resolve':
        target = TARGET_LABEL_RESOLVERS[event.action]?.(raw as string);
        return target != null;
      case 'raw':
        target = raw;
        break;
    }
    return true;
  });
  return describe ? `${prefix}${target}` : (target as string);
}

export function auditTargetLabel(event: AuditEvent): string {
  return present(event, false);
}

export function describeAuditEvent(event: AuditEvent): string {
  return present(event, true);
}
