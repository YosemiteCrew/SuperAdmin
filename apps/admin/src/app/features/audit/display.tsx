import { createElement } from 'react';
import { auditViewEntries, auditViewEntry } from '@/app/lib/native';
import { AUDIT_META, AUDIT_SEVERITY_LABELS, auditTargetLabel, describeAuditEvent } from './audit';
import { describeAuditTargetType, type AuditEvent } from './types';

function formatTimestamp(ms: number): string {
  return new Date(ms).toLocaleString('en-US', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  });
}

function entry(event: AuditEvent, timeline: boolean, showTarget: boolean) {
  const meta = AUDIT_META[event.action];
  const level = meta?.severity;
  return auditViewEntry(level, timeline, showTarget, createElement, {
    get id() {
      return event.id;
    },
    get iso() {
      return new Date(event.at).toISOString();
    },
    get when() {
      return formatTimestamp(event.at);
    },
    get actor() {
      return event.actorEmail;
    },
    get severity() {
      return AUDIT_SEVERITY_LABELS[level ?? 'info'];
    },
    get description() {
      return describeAuditEvent(event);
    },
    get label() {
      return (timeline ? AUDIT_META[event.action] : meta)?.label ?? event.action;
    },
    get target() {
      return auditTargetLabel(event);
    },
    get kind() {
      return describeAuditTargetType(event.targetType);
    },
  });
}

export function renderEntries(
  events: AuditEvent[],
  message: string | undefined,
  layout: 'table' | 'timeline',
  showTarget = false
) {
  const size = events.length;
  const timeline = layout === 'timeline';
  return auditViewEntries(
    timeline,
    typeof size === 'number' ? size : Number.NaN,
    message !== undefined,
    createElement,
    {
      message,
      get rows() {
        return events.map((event) => entry(event, timeline, Boolean(showTarget)));
      },
    }
  );
}
