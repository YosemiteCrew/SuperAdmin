import 'server-only';

import type { DataRequest } from '@superadmin/database';

import type { DataRequestPrefill } from '@/app/features/dataRequests/prefill';
import {
  daysUntilDue,
  describeDataRequestType,
  isOpenStatus,
  isOverdue,
  type DataRequestStatus,
} from '@/app/features/dataRequests/types';

import { RequestList, type RequestRow } from './RequestList';

function deadline(dueAt: Date, status: DataRequestStatus, now: Date): RequestRow['deadline'] {
  if (!isOpenStatus(status)) return null;
  const days = daysUntilDue(dueAt, now);
  if (isOverdue(dueAt, status, now)) return { days: Math.abs(days), tone: 'overdue' };
  return { days, tone: days <= 7 ? 'soon' : 'later' };
}

export function RequestsTable({
  requests,
  nowMs,
  prefill,
}: {
  readonly requests: DataRequest[];
  readonly nowMs: number;
  readonly prefill?: DataRequestPrefill;
}) {
  const now = new Date(nowMs);
  const rows = requests.map((request): RequestRow => {
    const status = request.status as DataRequestStatus;
    return {
      id: request.id,
      subjectEmail: request.subjectEmail,
      type: describeDataRequestType(request.type),
      status,
      received: request.receivedAt.toLocaleDateString('en-US', { timeZone: 'UTC' }),
      deadline: deadline(request.dueAt, status, now),
    };
  });

  return (
    <RequestList
      requests={rows}
      maxReceivedOn={new Date(nowMs + 86_400_000).toISOString().slice(0, 10)}
      prefill={prefill}
    />
  );
}
