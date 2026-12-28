import type { Metadata } from 'next';
import { createElement } from 'react';
import Link from 'next/link';
import { notFound } from 'next/navigation';

import { requireSuperAdmin } from '@/app/config/backend';
import { describeContactRequestStatus } from '@/app/features/contact/labels';
import { getDataRequest } from '@/app/features/dataRequests/store';
import {
  collectSubjectData,
  type SubjectDataExport,
} from '@/app/features/dataRequests/subjectData';
import {
  describeDataRequestStatus,
  describeDataRequestType,
} from '@/app/features/dataRequests/types';
import { isSectionError } from '@/app/lib/exportSection';
import {
  consentDate as formatUtc,
  privacyCanErase,
  privacyRecord,
  privacyLedger,
  privacyHistory,
  privacyLead,
  privacyBody,
  privacySectionCount,
  privacySubject,
} from '@/app/lib/native';

import { EraseSubjectDataButton } from './EraseSubjectDataButton';
import { ExportSubjectDataButton } from './ExportSubjectDataButton';

export const metadata: Metadata = {
  title: 'Subject record',
};

function formatDate(iso: string): string {
  return formatUtc(new Date(iso).getTime(), false);
}

function LeadBody({ lead }: Readonly<{ lead: SubjectDataExport['lead'] }>) {
  return privacyBody(
    'lead',
    lead,
    isSectionError,
    (value) => privacyLead(value, formatDate, describeContactRequestStatus, createElement),
    createElement
  );
}

function ConsentBody({ consent }: Readonly<{ consent: SubjectDataExport['consent'] }>) {
  return privacyBody(
    'consent',
    consent,
    isSectionError,
    (records) => privacyLedger(records, formatDate, createElement),
    createElement
  );
}

function RequestsBody({
  requests,
  currentId,
}: Readonly<{ requests: SubjectDataExport['dataRequests']; currentId: string }>) {
  return privacyBody(
    'dataRequests',
    requests,
    isSectionError,
    (rows) =>
      privacyHistory(
        rows,
        currentId,
        formatDate,
        describeDataRequestType,
        describeDataRequestStatus,
        createElement
      ),
    createElement
  );
}

/**
 * Everything the panel holds about the subject of one data request, so an
 * operator can answer it without opening a database console against the
 * compliance register.
 */
export default async function SubjectRecordPage({
  params,
}: Readonly<{ params: Promise<{ id: string }> }>) {
  await requireSuperAdmin('page');

  const { id } = await params;
  const { request, email } = privacySubject(await getDataRequest(id), notFound);
  const data = await collectSubjectData(email);

  return privacyRecord(
    {
      back: (
        <Link
          href="/privacy/requests"
          className="text-sm text-[color:var(--ink-muted)] hover:text-[color:var(--ink)]"
        >
          ← Back to data requests
        </Link>
      ),
      email: data.subjectEmail,
      kind: request.type,
      received: formatDate(request.receivedAt.toISOString()),
      download: <ExportSubjectDataButton requestId={request.id} />,
      erase: privacyCanErase(request.type) && <EraseSubjectDataButton requestId={request.id} />,
      lead: <LeadBody lead={data.lead} />,
      consentCount: privacySectionCount(data, 'consent', isSectionError),
      consent: <ConsentBody consent={data.consent} />,
      requestCount: privacySectionCount(data, 'dataRequests', isSectionError),
      requests: <RequestsBody requests={data.dataRequests} currentId={request.id} />,
    },
    createElement
  );
}
