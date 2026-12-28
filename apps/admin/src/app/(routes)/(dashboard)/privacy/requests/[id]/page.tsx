import type { Metadata } from 'next';
import { createElement } from 'react';
import Link from 'next/link';
import { notFound } from 'next/navigation';

import { requireSuperAdmin } from '@/app/config/backend';
import { describeContactRequestStatus } from '@/app/features/contact/labels';
import { getDataRequest } from '@/app/features/dataRequests/store';
import {
  collectSubjectData,
  type SubjectConsentRecord,
  type SubjectDataExport,
  type SubjectDataRequest,
  type SubjectLead,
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
  privacySection,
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

function SectionError() {
  return (
    <p className="text-sm text-[color:var(--danger-text)]">
      This section could not be read. The rest of the record below is still complete — re-run the
      export before answering, so nothing held is left out of the reply.
    </p>
  );
}

function Empty({ what }: Readonly<{ what: string }>) {
  return <p className="text-sm text-[color:var(--ink-muted)]">Nothing held: {what}.</p>;
}

function LeadSection({ lead }: Readonly<{ lead: SubjectLead }>) {
  return privacyLead(lead, formatDate, describeContactRequestStatus, createElement);
}

function ConsentSection({ records }: Readonly<{ records: SubjectConsentRecord[] }>) {
  return privacyLedger(records, formatDate, createElement);
}

function RequestsSection({
  requests,
  currentId,
}: Readonly<{ requests: SubjectDataRequest[]; currentId: string }>) {
  return privacyHistory(
    requests,
    currentId,
    formatDate,
    describeDataRequestType,
    describeDataRequestStatus,
    createElement
  );
}

function LeadBody({ lead }: Readonly<{ lead: SubjectDataExport['lead'] }>) {
  const section = privacySection('lead', lead, isSectionError);
  if (section.kind === 'error') return <SectionError />;
  if (section.kind === 'empty') return <Empty what={section.what} />;
  return <LeadSection lead={section.value} />;
}

function ConsentBody({ consent }: Readonly<{ consent: SubjectDataExport['consent'] }>) {
  const section = privacySection('consent', consent, isSectionError);
  if (section.kind === 'error') return <SectionError />;
  if (section.kind === 'empty') return <Empty what={section.what} />;
  return <ConsentSection records={section.value} />;
}

function RequestsBody({
  requests,
  currentId,
}: Readonly<{ requests: SubjectDataExport['dataRequests']; currentId: string }>) {
  const section = privacySection('dataRequests', requests, isSectionError);
  if (section.kind === 'error') return <SectionError />;
  return <RequestsSection requests={section.value} currentId={currentId} />;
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
