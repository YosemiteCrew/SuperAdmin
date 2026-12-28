import 'server-only';

import { createElement } from 'react';
import Link from 'next/link';

import type { DataRequestPrefill } from '@/app/features/dataRequests/prefill';
import { DATA_REQUEST_STATUS_LABELS } from '@/app/features/dataRequests/types';
import { privacyRequestTable } from '@/app/lib/native';
import { LogForm, StatusControl, type RequestRow } from './RequestControls';

export type { RequestRow } from './RequestControls';

export function RequestList({
  requests,
  maxReceivedOn,
  prefill,
}: {
  readonly requests: readonly RequestRow[];
  readonly maxReceivedOn: string;
  readonly prefill?: DataRequestPrefill;
}) {
  const form = (
    <LogForm
      key={`${prefill?.subjectEmail ?? ''}:${prefill?.type ?? ''}`}
      maxReceivedOn={maxReceivedOn}
      prefill={prefill}
    />
  );
  const rows = requests.map((request) => ({
    id: request.id,
    subject: (
      <Link href={`/privacy/requests/${request.id}`} className="hover:underline">
        {request.subjectEmail}
      </Link>
    ),
    type: request.type,
    received: request.received,
    deadline: request.deadline,
    status: request.status,
    label: DATA_REQUEST_STATUS_LABELS[request.status],
    control: <StatusControl key={`${request.id}:${request.status}`} request={request} />,
  }));
  return privacyRequestTable(form, rows, createElement);
}
