import 'server-only';

import type { AuditFilterOptions } from '@/app/features/audit/filter';
import type { AuditEvent } from '@/app/features/audit/types';
import type { ConsentSubmission } from '@/app/features/consent/types';
import type { ContactSubmission } from '@/app/features/contact/intake';

interface NativeApi {
  filterAuditEvents(events: AuditEvent[], options: AuditFilterOptions): AuditEvent[];
  auditSearch(value: string): string;
  auditPage(
    total: number,
    requested: number,
    size: number
  ): {
    page: number;
    totalPages: number;
    start: number;
    end: number;
  };
  escapeCsvField(value: string): string;
  rowsToCsv(headers: readonly string[], rows: string[][]): string;
  usersCsv(rows: [string, string, string, string, string][]): string;
  auditCsv(rows: [string, string, string, string, string, string][]): string;

  parseConsentSubmission(
    body: Record<string, unknown>,
    userAgent?: string
  ): ConsentSubmission | null;

  parseContact(body: Record<string, unknown>): Omit<ContactSubmission, 'submittedAt'> | null;
  isHoneypotTripped(body: Record<string, unknown>): boolean;
  contactLimits(): Readonly<{
    email: number;
    name: number;
    company: number;
    phone: number;
    subject: number;
    message: number;
    sourceUrl: number;
    sourceRequestId: number;
  }>;
}

const load = process.getBuiltinModule('node:module').createRequire(`${process.cwd()}/package.json`);
const native: NativeApi = load('./native/index.node');

export const {
  filterAuditEvents,
  auditSearch,
  auditPage,
  contactLimits,
  isHoneypotTripped,
  parseContact,
  parseConsentSubmission,
  auditCsv,
  usersCsv,
  escapeCsvField,
  rowsToCsv,
} = native;
