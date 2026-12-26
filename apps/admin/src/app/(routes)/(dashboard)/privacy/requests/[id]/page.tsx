import type { Metadata } from 'next';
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
  privacyCanErase,
  privacyConsent,
  privacyCurrent,
  privacyLeadFields,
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
  return new Date(iso).toLocaleString('en-US', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
    timeZone: 'UTC',
  });
}

function Section({
  title,
  count,
  children,
}: Readonly<{ title: string; count?: number; children: React.ReactNode }>) {
  return (
    <section className="rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)]">
      <header className="flex items-baseline gap-2 border-b border-[var(--hairline)] px-4 py-3">
        <h2 className="text-sm font-semibold text-[color:var(--ink)]">{title}</h2>
        {count !== undefined && (
          <span className="text-xs text-[color:var(--ink-muted)]">{count}</span>
        )}
      </header>
      <div className="px-4 py-3 text-sm text-[color:var(--ink-muted)]">{children}</div>
    </section>
  );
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

function Field({ label, value }: Readonly<{ label: string; value: string | null }>) {
  return (
    <div>
      <dt className="text-xs uppercase tracking-wide text-[color:var(--ink-faint)]">{label}</dt>
      <dd className="text-sm text-[color:var(--ink)]">{value ?? '—'}</dd>
    </div>
  );
}

function LeadSection({ lead }: Readonly<{ lead: SubjectLead }>) {
  const fields = privacyLeadFields(lead, formatDate);
  return (
    <div className="space-y-4">
      <dl className="grid grid-cols-2 gap-3 md:grid-cols-4">
        <Field {...fields[0]} />
        <Field {...fields[1]} />
        <Field {...fields[2]} />
        <Field {...fields[3]} />
        <Field {...fields[4]} />
        <Field {...fields[5]} />
        <Field {...fields[6]} />
      </dl>

      <div>
        <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-[color:var(--ink-faint)]">
          Contact submissions ({lead.requests.length})
        </h3>
        {lead.requests.length === 0 ? (
          <Empty what="no contact-form submissions from this address" />
        ) : (
          <ul className="space-y-3">
            {lead.requests.map((r) => (
              <li
                key={r.id}
                className="rounded-[11px] border border-[var(--hairline)] bg-[var(--inset)] px-3 py-2"
              >
                <p className="text-xs text-[color:var(--ink-muted)]">
                  {formatDate(r.createdAt)} · {describeContactRequestStatus(r.status)}
                  {r.sourceUrl ? ` · ${r.sourceUrl}` : ''}
                </p>
                {r.subject && (
                  <p className="text-sm font-medium text-[color:var(--ink)]">{r.subject}</p>
                )}
                <p className="whitespace-pre-wrap text-sm text-[color:var(--ink-muted)]">
                  {r.message}
                </p>
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}

function ConsentSection({ records }: Readonly<{ records: SubjectConsentRecord[] }>) {
  return (
    <ul className="space-y-4">
      {records.map((s) => (
        <li key={s.id}>
          <p className="text-xs text-[color:var(--ink-muted)]">
            Consent id {s.consentId} · first seen {formatDate(s.createdAt)}
            {s.userId ? ` · linked account ${s.userId}` : ''}
          </p>
          <ul className="mt-1 space-y-1">
            {s.events.map((e, i) => (
              <li key={`${s.id}-${i}`} className="text-sm text-[color:var(--ink-muted)]">
                {formatDate(e.at)} · {e.category} · <span {...privacyConsent(e)} /> · {e.source}
                {e.policyVersion ? ` · policy ${e.policyVersion}` : ''}
              </li>
            ))}
          </ul>
        </li>
      ))}
    </ul>
  );
}

function RequestsSection({
  requests,
  currentId,
}: Readonly<{ requests: SubjectDataRequest[]; currentId: string }>) {
  return (
    <ul className="space-y-2">
      {requests.map((r) => (
        <li key={r.id} className="text-sm text-[color:var(--ink-muted)]">
          {formatDate(r.receivedAt)} · {describeDataRequestType(r.type)} ·{' '}
          {describeDataRequestStatus(r.status)} · due {formatDate(r.dueAt)}
          {privacyCurrent(r.id, currentId) && (
            <span className="ml-2 text-xs text-[color:var(--ink-faint)]">(this request)</span>
          )}
          {r.notes && <p className="text-xs text-[color:var(--ink-muted)]">{r.notes}</p>}
        </li>
      ))}
    </ul>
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

  return (
    <div className="space-y-6 p-6">
      <div>
        <Link
          href="/privacy/requests"
          className="text-sm text-[color:var(--ink-muted)] hover:text-[color:var(--ink)]"
        >
          ← Back to data requests
        </Link>
      </div>

      <header className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold text-[color:var(--ink)]">{data.subjectEmail}</h1>
          <p className="mt-1 text-sm text-[color:var(--ink-muted)]">
            Everything this panel holds about the address, for the {request.type} request received{' '}
            {formatDate(request.receivedAt.toISOString())}. Data held elsewhere in the platform is
            not covered here.
          </p>
        </div>
        <div className="flex flex-col items-end gap-2">
          <ExportSubjectDataButton requestId={request.id} />
          {/* Only on a request that asked for one: the action refuses on any
              other type anyway, and offering it would invite a mis-click. */}
          {privacyCanErase(request.type) && <EraseSubjectDataButton requestId={request.id} />}
        </div>
      </header>

      <Section title="Marketing lead and contact submissions">
        <LeadBody lead={data.lead} />
      </Section>

      <Section title="Consent ledger" count={privacySectionCount(data, 'consent', isSectionError)}>
        <ConsentBody consent={data.consent} />
      </Section>

      <Section
        title="Rights requests from this address"
        count={privacySectionCount(data, 'dataRequests', isSectionError)}
      >
        <RequestsBody requests={data.dataRequests} currentId={request.id} />
      </Section>
    </div>
  );
}
