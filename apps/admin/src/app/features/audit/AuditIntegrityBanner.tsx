import { auditViewBanner, auditViewReasons, auditViewWording } from '@/app/lib/native';
import type { AuditChainStatus } from './types';

type Tone = 'ok' | 'partial' | 'broken';

// An intact chain is a good status, so it takes the green badge palette; the
// dot keeps bare --success, matching the live dots elsewhere.
const TONE_CLASS: Record<Tone, string> = {
  ok: 'border-[var(--success)]/40 bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]',
  partial: 'border-[var(--warn-border)] bg-[var(--warn-bg)] text-[color:var(--warn-text)]',
  broken: 'border-[var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]',
};

const TONE_DOT: Record<Tone, string> = {
  ok: 'bg-[var(--success)]',
  partial: 'bg-[var(--warn)]',
  broken: 'bg-[var(--danger)]',
};

const [reasons, LINK_BROKEN_DETAIL] = auditViewReasons();
const BROKEN_REASON = Object.fromEntries(reasons);

function Banner({
  tone,
  title,
  role,
  detail,
}: Readonly<{ tone: Tone; title: string; role: 'status' | 'alert'; detail: string }>) {
  return (
    <div
      // A failed check is an alert (announced); an intact log is a passive status.
      role={role}
      className={`flex items-start gap-3 rounded-2xl border px-4 py-3 text-sm ${TONE_CLASS[tone]}`}
    >
      <span
        aria-hidden
        className={`mt-1.5 inline-block h-2 w-2 flex-none rounded-full ${TONE_DOT[tone]}`}
      />
      <span className="flex flex-col gap-0.5">
        <span className="font-medium">{title}</span>
        {/* No resting opacity: each tone's ink already sits near 4.5 on its own
            tint, so dimming it drops the detail line under AA in light. The
            weight on the title carries the hierarchy instead. */}
        <span>{detail}</span>
      </span>
    </div>
  );
}

/**
 * Surfaces the result of {@link verifyAuditChain}: a passive "verified" status
 * when the hash chain is intact, and a prominent alert when it broke. Renders
 * nothing when there is nothing to verify (empty log).
 */
export function AuditIntegrityBanner({ status }: Readonly<{ status: AuditChainStatus }>) {
  const plan = auditViewBanner((fact) => {
    switch (fact) {
      case 'read-failed':
      case 'invalid-record':
        return status.reason === fact;
      case 'empty':
        return status.total === 0;
      case 'ok':
        return Boolean(status.ok);
      case 'partial':
        return status.length < status.total;
      case 'located':
        return Boolean(status.brokenAtId);
    }
  });
  if (!plan) return null;
  const { state, located, ...banner } = plan;
  if (state === 'unavailable') {
    return (
      <Banner {...banner} detail="The audit log could not be read to verify its hash chain." />
    );
  }

  if (state === 'invalid') {
    const where = located ? ` (entry ${status.brokenAtId})` : '';
    return (
      <Banner
        {...banner}
        detail={`A stored entry${where} is not a well-formed audit record, so the log could not be verified. The log may have been tampered with.`}
      />
    );
  }

  if (state === 'broken') {
    const where = located ? ` at entry ${status.brokenAtId}` : '';
    const why = (status.reason && BROKEN_REASON[status.reason]) ?? LINK_BROKEN_DETAIL;
    return (
      <Banner
        {...banner}
        detail={`The hash chain broke${where}: ${why}. The log may have been tampered with.`}
      />
    );
  }

  if (state === 'partial') {
    const unverified = status.total - status.length;
    return (
      <Banner
        {...banner}
        detail={`${status.length} of ${status.total} entries verified; ${unverified} older ${auditViewWording(
          true,
          unverified === 1
        )} tamper-evidence.`}
      />
    );
  }

  return (
    <Banner
      {...banner}
      detail={`All ${status.total} ${auditViewWording(false, status.total === 1)} an intact hash chain.`}
    />
  );
}
