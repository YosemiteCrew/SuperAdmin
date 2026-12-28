import 'server-only';

import { createElement } from 'react';
import Link from 'next/link';

import type { DataRequestPrefill } from '@/app/features/dataRequests/prefill';
import type { DataRequestStatus, RequestDeadline } from '@/app/features/dataRequests/types';
import { privacyRequestTable } from '@/app/lib/native';
import { LogForm, StatusControl } from './RequestControls';

export interface RequestRow {
  id: string;
  subjectEmail: string;
  type: string;
  status: DataRequestStatus;
  received: string;
  deadline: RequestDeadline;
}

export function RequestList({
  requests,
  maxReceivedOn,
  prefill,
}: {
  readonly requests: readonly RequestRow[];
  readonly maxReceivedOn: string;
  readonly prefill?: DataRequestPrefill;
}) {
  return privacyRequestTable(requests, maxReceivedOn, prefill, {
    createElement,
    Link,
    LogForm,
    StatusControl,
  });
}
