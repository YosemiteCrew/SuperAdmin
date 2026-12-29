import { skipLink } from '@/app/lib/native';

export function SkipLink() {
  const { href, label } = skipLink();
  return (
    <a
      href={href}
      className="sr-only focus:not-sr-only focus:absolute focus:top-0 focus:left-0 focus:z-50 focus:p-4 focus:bg-surface focus:text-[color:var(--ink)]"
    >
      {label}
    </a>
  );
}
