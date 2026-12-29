import 'server-only';

import { createElement } from 'react';
import type { DataRequest } from '@superadmin/database';

import type { DataRequestPrefill } from '@/app/features/dataRequests/prefill';
import { privacyRequestList } from '@/app/lib/native';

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
  return privacyRequestList(requests, nowMs, prefill, RequestList, createElement);
}
