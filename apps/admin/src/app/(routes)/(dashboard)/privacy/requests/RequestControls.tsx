'use client';

import { type ReactNode, type SyntheticEvent, useState, useTransition } from 'react';

import { logDataRequestAction, updateDataRequestStatusAction } from './actions';
import type { ActionResult } from './actions';

const CARD =
  'overflow-hidden rounded-[18px] border border-[var(--hairline)] bg-[var(--screen)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]';
export function StatusControl({ children }: { readonly children: ReactNode }) {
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
      {children}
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
  prefilled,
  children,
}: {
  readonly prefilled: boolean;
  readonly children: ReactNode;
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
        {children}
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
      {prefilled && !result?.ok && (
        <p className="mt-2 text-[12.5px] text-[color:var(--ink-muted)]">
          Filled in from a contact request. Check it, set the date it was received, and log it.
        </p>
      )}
    </div>
  );
}
