import type { CategoryState } from './store';

const BADGE =
  'inline-flex rounded-full border px-[10px] py-[3px] text-[10px] font-bold uppercase tracking-[0.08em]';

const STATE_STYLE: Record<CategoryState, string> = {
  granted:
    'border-[var(--avatar-green-ink)]/30 bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]',
  withdrawn: 'border-[var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]',
  unset: 'border-[var(--hairline)] bg-[var(--inset)] text-[color:var(--ink-faint)]',
};

export function StateBadge({
  state,
  labels,
}: Readonly<{ state: CategoryState; labels: Readonly<Record<CategoryState, string>> }>) {
  return <span className={`${BADGE} ${STATE_STYLE[state]}`}>{labels[state]}</span>;
}
