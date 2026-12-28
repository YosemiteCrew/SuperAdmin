export type Avatar = readonly [tone: 0 | 1 | 2, units: readonly number[]];

const PALETTE = [
  'bg-[var(--avatar-violet-bg)] text-[color:var(--avatar-violet-ink)]',
  'bg-[var(--avatar-green-bg)] text-[color:var(--avatar-green-ink)]',
  'bg-[var(--avatar-amber-bg)] text-[color:var(--avatar-amber-ink)]',
];

const size = {
  admin:
    'inline-flex h-[34px] w-[34px] shrink-0 items-center justify-center rounded-full text-[11.5px] font-bold',
  user: 'flex h-[30px] w-[30px] flex-none items-center justify-center rounded-full text-[10.5px] font-bold',
};

export function TableAvatar({
  avatar: [tone, units],
  kind,
}: Readonly<{ avatar: Avatar; kind: keyof typeof size }>) {
  const initials =
    kind === 'admin'
      ? units.map((unit) => String.fromCodePoint(unit).toUpperCase()).join('')
      : String.fromCodePoint(...units).toUpperCase();
  return (
    <span aria-hidden className={`${size[kind]} ${PALETTE[tone]}`}>
      {initials}
    </span>
  );
}
