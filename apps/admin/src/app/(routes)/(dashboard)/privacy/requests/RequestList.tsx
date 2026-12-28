import 'server-only';

import { createElement } from 'react';
import Link from 'next/link';

import type { DataRequestPrefill } from '@/app/features/dataRequests/prefill';
import {
  DATA_REQUEST_STATUS_LABELS,
  type DataRequestStatus,
  type RequestDeadline,
} from '@/app/features/dataRequests/types';
import { privacyLogFields, privacyRequestTable, privacyUpdateFields } from '@/app/lib/native';
import { LogForm, StatusControl } from './RequestControls';

export interface RequestRow {
  id: string;
  subjectEmail: string;
  type: string;
  status: DataRequestStatus;
  received: string;
  deadline: RequestDeadline;
}

function statusControl(request: RequestRow) {
  const [identity, expected, label, status] = privacyUpdateFields(request, createElement);
  return (
    <StatusControl key={`${request.id}:${request.status}`}>
      {identity}
      {expected}
      {label}
      {status}
    </StatusControl>
  );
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
  const [email, kind, received, notes] = privacyLogFields(
    prefill?.subjectEmail,
    prefill?.type,
    maxReceivedOn,
    createElement
  );
  const form = (
    <LogForm
      key={`${prefill?.subjectEmail ?? ''}:${prefill?.type ?? ''}`}
      prefilled={Boolean(prefill?.subjectEmail)}
    >
      {email}
      {kind}
      {received}
      {notes}
    </LogForm>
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
    control: statusControl(request),
  }));
  return privacyRequestTable(form, rows, createElement);
}
