import { consentInitials } from '@/app/lib/native';

export function emailInitials(email: string | null): string {
  if (!email) return '—';
  const [local] = email.split('@', 1);
  const offsets = consentInitials(local.replace(/[^._-]/g, 'x'));
  return (
    offsets
      .map((index) => local[index])
      .join('')
      .toUpperCase() || '—'
  );
}
