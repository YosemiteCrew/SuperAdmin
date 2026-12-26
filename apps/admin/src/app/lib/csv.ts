import { rowsToCsv as encode } from '@superadmin/native';

export { escapeCsvField } from '@superadmin/native';

export function rowsToCsv(
  headers: readonly string[],
  rows: ReadonlyArray<ReadonlyArray<string | number>>
): string {
  return encode(
    headers,
    rows.map((row) => row.map(String))
  );
}
