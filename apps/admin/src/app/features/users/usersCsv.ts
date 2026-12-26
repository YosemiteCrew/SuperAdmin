import { usersCsv } from '@superadmin/native';

export interface UserCsvRow {
  email: string;
  methods: string;
  tenants: string;
  joined: string;
  userId: string;
}

/** Serialises user rows into a CSV string with a header row. */
export function usersToCsv(rows: UserCsvRow[]): string {
  return usersCsv(rows.map((row) => [row.email, row.methods, row.tenants, row.joined, row.userId]));
}
