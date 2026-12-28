import 'server-only';

import type { DataRequest } from '@superadmin/database';

import type { DataRequestPrefill } from '@/app/features/dataRequests/prefill';
import { describeDataRequestType } from '@/app/features/dataRequests/types';
import { privacyReceivedLimit, privacyRequestRow } from '@/app/lib/native';

import { RequestList } from './RequestList';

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
  const rows = requests.map((request) => privacyRequestRow(request, now, describeDataRequestType));
  return (
    <RequestList requests={rows} maxReceivedOn={privacyReceivedLimit(nowMs)} prefill={prefill} />
  );
}
