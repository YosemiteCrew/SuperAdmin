import { rowsToCsv as encode } from '@/app/lib/native';

export { escapeCsvField } from '@/app/lib/native';

export function rowsToCsv(
  headers: readonly string[],
  rows: ReadonlyArray<ReadonlyArray<string | number>>
): string {
  return encode(
    headers,
    rows.map((row) => row.map(String))
  );
}
