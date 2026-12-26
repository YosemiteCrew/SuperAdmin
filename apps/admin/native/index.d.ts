export function escapeCsvField(value: string): string;
export function rowsToCsv(headers: readonly string[], rows: string[][]): string;
export function usersCsv(rows: [string, string, string, string, string][]): string;
export function auditCsv(rows: [string, string, string, string, string, string][]): string;

export function parseConsentSubmission(
  body: Record<string, unknown>,
  userAgent?: string
): import('../src/app/features/consent/types').ConsentSubmission | null;
