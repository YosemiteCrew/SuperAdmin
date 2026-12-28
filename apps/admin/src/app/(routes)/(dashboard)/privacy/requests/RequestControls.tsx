'use client';

import { type SyntheticEvent, useState, useTransition } from 'react';

import type { DataRequestPrefill } from '@/app/features/dataRequests/prefill';
import {
  DATA_REQUEST_STATUS_LABELS,
  DATA_REQUEST_TYPE_LABELS,
  REQUEST_STATUSES,
  REQUEST_TYPES,
  type DataRequestStatus,
  type RequestDeadline,
} from '@/app/features/dataRequests/types';
import { logDataRequestAction, updateDataRequestStatusAction } from './actions';
import type { ActionResult } from './actions';

const CARD =
  'overflow-hidden rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]';
const FIELD =
  'h-[38px] rounded-[11px] border-[1.5px] border-[color:var(--hairline)] bg-[var(--field-bg)] px-3 text-[13px] text-[color:var(--ink)] outline-none transition-colors placeholder:text-[color:var(--ink-faint)] focus:border-[color:var(--blue)]';
const FIELD_LABEL = 'text-[11px] font-semibold text-[color:var(--ink-soft)]';

export interface RequestRow {
  id: string;
  subjectEmail: string;
  type: string;
  status: DataRequestStatus;
  received: string;
  deadline: RequestDeadline;
}

export function StatusControl({ request }: { readonly request: RequestRow }) {
  const [result, setResult] = useState<ActionResult | null>(null);
  const [isPending, startTransition] = useTransition();

  function handleSubmit(event: SyntheticEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    startTransition(async () => {
      setResult(await updateDataRequestStatusAction(new FormData(form)));
    });
  }

  return (
    <form onSubmit={handleSubmit} className="flex items-center gap-2">
      <input type="hidden" name="id" value={request.id} />
      <input type="hidden" name="expectedStatus" value={request.status} />
      <label className="sr-only" htmlFor={`status-${request.id}`}>
        Status for {request.subjectEmail}
      </label>
      <select
        id={`status-${request.id}`}
        name="status"
        defaultValue={request.status}
        className="h-[28px] rounded-full border border-[color:var(--hairline)] bg-[var(--field-bg)] px-3 text-[11.5px] font-semibold text-[color:var(--ink)] outline-none transition-colors focus:border-[color:var(--blue)]"
      >
        {REQUEST_STATUSES.map((s) => (
          <option key={s} value={s}>
            {DATA_REQUEST_STATUS_LABELS[s]}
          </option>
        ))}
      </select>
      <button
        type="submit"
        disabled={isPending}
        className="inline-flex h-8 items-center rounded-full border border-[color:var(--divider)] px-[14px] text-[12.5px] font-semibold text-[color:var(--ink)] transition-colors hover:bg-[var(--surface-soft)] disabled:opacity-60"
      >
        {isPending ? 'Saving...' : 'Update'}
      </button>
      {result && !result.ok && (
        <span role="alert" className="text-[11.5px] text-[color:var(--danger-text)]">
          {result.error}
        </span>
      )}
    </form>
  );
}

export function LogForm({
  maxReceivedOn,
  prefill,
}: {
  readonly maxReceivedOn: string;
  readonly prefill?: DataRequestPrefill;
}) {
  const [result, setResult] = useState<ActionResult | null>(null);
  const [isPending, startTransition] = useTransition();

  function handleSubmit(event: SyntheticEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    startTransition(async () => {
      const nextResult = await logDataRequestAction(new FormData(form));
      setResult(nextResult);
      if (nextResult.ok) form.reset();
    });
  }

  return (
    <div className={`${CARD} px-5 py-[14px]`}>
      <form onSubmit={handleSubmit} className="flex flex-wrap items-end gap-3">
        <div className="flex w-[250px] flex-col gap-1">
          {/* The design puts the card title where this field's label would sit.
              The visible label is kept for screen readers rather than dropped. */}
          <h2 className="text-[11.5px] font-bold text-[color:var(--ink)]">
            Log a data-subject request
          </h2>
          <label htmlFor="dr-email" className="sr-only">
            Subject email
          </label>
          <input
            id="dr-email"
            name="subjectEmail"
            type="email"
            required
            defaultValue={prefill?.subjectEmail}
            placeholder="person@example.com"
            className={FIELD}
          />
        </div>
        <div className="flex w-[150px] flex-col gap-1">
          <label htmlFor="dr-type" className={FIELD_LABEL}>
            Type
          </label>
          <select id="dr-type" name="type" defaultValue={prefill?.type} className={FIELD}>
            {REQUEST_TYPES.map((t) => (
              <option key={t} value={t}>
                {DATA_REQUEST_TYPE_LABELS[t]}
              </option>
            ))}
          </select>
        </div>
        <div className="flex w-[155px] flex-col gap-1">
          <label htmlFor="dr-received-on" className={FIELD_LABEL}>
            Received on
          </label>
          <input
            id="dr-received-on"
            name="receivedOn"
            type="date"
            max={maxReceivedOn}
            required
            className={FIELD}
          />
        </div>
        <div className="flex min-w-[200px] flex-1 flex-col gap-1">
          <label htmlFor="dr-notes" className={FIELD_LABEL}>
            Notes (optional)
          </label>
          <input
            id="dr-notes"
            name="notes"
            placeholder="Context, verification status, ticket ref…"
            className={FIELD}
          />
        </div>
        <button
          type="submit"
          disabled={isPending}
          className="yc-primary-button inline-flex h-[38px] items-center justify-center rounded-full bg-[var(--btn)] px-[18px] text-[13px] font-semibold text-[color:var(--btn-ink)] disabled:opacity-60"
        >
          <span>{isPending ? 'Logging...' : 'Log request'}</span>
        </button>
      </form>
      {result && !result.ok && (
        <p role="alert" className="mt-2 text-[13px] text-[color:var(--danger-text)]">
          {result.error}
        </p>
      )}
      {result?.ok && (
        <output className="mt-2 text-[13px] text-[color:var(--avatar-green-ink)]">
          Request logged. The one-month response clock uses the recorded received date.
        </output>
      )}
      {prefill?.subjectEmail && !result?.ok && (
        <p className="mt-2 text-[12.5px] text-[color:var(--ink-muted)]">
          Filled in from a contact request. Check it, set the date it was received, and log it.
        </p>
      )}
    </div>
  );
}
