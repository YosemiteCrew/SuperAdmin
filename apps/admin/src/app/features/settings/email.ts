import { validEmailShape } from '@/app/lib/native';

/** Lightweight email sanity check; authoritative validation remains downstream. */
export function isValidEmail(value: string): boolean {
  // Match code units, so an astral character contributes two positions.
  const shape = value.replace(/[\s\S]/g, (unit) => {
    if (unit === '@') return 'A';
    if (unit === '.') return 'D';
    return /\s/u.test(unit) ? ' ' : 'X';
  });
  return validEmailShape(shape);
}
