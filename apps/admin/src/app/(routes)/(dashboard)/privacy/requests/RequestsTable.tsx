import 'server-only';

import type { DataRequest } from '@superadmin/database';

import type { DataRequestPrefill } from '@/app/features/dataRequests/prefill';
import { describeDataRequestType, type DataRequestStatus } from '@/app/features/dataRequests/types';
import { privacyDeadline } from '@/app/lib/native';

import { RequestList, type RequestRow } from './RequestList';

export function RequestsTable({
  requests,
  nowMs,
  prefill,
}: {
  readonly requests: DataRequest[];
  readonly nowMs: number;
  readonly prefill?: DataRequestPrefill;
}) {
  const now = new Date(nowMs).getTime();
  const rows = requests.map((request): RequestRow => {
    const status = request.status as DataRequestStatus;
    return {
      id: request.id,
      subjectEmail: request.subjectEmail,
      type: describeDataRequestType(request.type),
      status,
      received: request.receivedAt.toLocaleDateString('en-US', { timeZone: 'UTC' }),
      deadline: privacyDeadline(status, now, request.dueAt),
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
