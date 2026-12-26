import Link from 'next/link';

/** The missing-page message, without a landmark so either layout can host it. */
export function NotFoundMessage() {
  return (
    <div className="flex min-h-[60vh] flex-col items-center justify-center gap-4 px-6 text-center">
      <h1
        className="text-[34px] font-normal tracking-[-0.02em] text-[color:var(--ink)]"
        style={{ fontFamily: 'var(--font-serif-display)' }}
      >
        Page not found
      </h1>
      <p className="max-w-md text-sm leading-[1.65] text-[color:var(--ink-muted)]">
        There is nothing at this address. It may have been removed, or the link may be mistyped.
      </p>
      <Link
        href="/dashboard"
        className="mt-1.5 inline-flex h-[42px] items-center rounded-full border border-[color:var(--divider)] px-[22px] text-[13.5px] font-semibold text-[color:var(--ink)] transition-colors hover:border-[color:var(--hairline-hover)] hover:bg-[var(--inset)]"
      >
        Back to the dashboard
      </Link>
    </div>
  );
}
