import { filterAuditEvents, paginate } from '@/app/features/audit/filter';
import type { AuditEvent } from '@/app/features/audit/types';
import { approvalQueue } from '@/app/features/organizations/approvals';
import type { SuperAdminOrganization } from '@/app/features/organizations/types';
import { isMobileAppUser, recipeIdsForUserType } from '@/app/features/users/filter';

function entry(id: string, at: number, targetLabel?: string): AuditEvent {
  return {
    id,
    at,
    actorId: 'staff',
    actorEmail: 'staff@example.test',
    action: 'org.verify',
    targetType: 'organization',
    targetId: id,
    targetLabel,
  };
}

test('retains the original rows for missing and empty labels and inclusive times', () => {
  const absent = entry('missing', 7);
  delete absent.targetLabel;
  const empty = { ...entry('empty', 9), targetLabel: null };
  const rows = [entry('early', 6), absent, empty, entry('late', 10)] as AuditEvent[];
  const result = filterAuditEvents(rows, { from: 7, to: 9, search: 'TEST  ' });
  expect(result).toHaveLength(2);
  expect(result[0]).toBe(absent);
  expect(result[1]).toBe(empty);
  expect(filterAuditEvents(rows, { search: 'test  empty' })).toEqual([empty]);
});

test('searches Unicode names and keeps the final page boundary', () => {
  const names = [entry('one', 5, 'Åland'), entry('two', 5, 'Other'), entry('three', 5, 'ÅLAND')];
  const result = filterAuditEvents(names, { search: '\uFEFFåland ' });
  expect(paginate(result, 9, 1)).toStrictEqual({
    items: [names[2]],
    page: 2,
    totalPages: 2,
    total: 2,
  });
  expect(paginate(result, 0, 1).items[0]).toBe(names[0]);
});

test('keeps equal approval dates stable and unreadable dates last', () => {
  const rows: SuperAdminOrganization[] = ['?', '2026-01-02', '2026-01-02', '', '2026-01-01'].map(
    (createdAt, i) => ({
      id: String(i),
      name: 'Clinic',
      type: 'HOSPITAL',
      isActive: true,
      isVerified: false,
      memberCount: 1,
      createdAt,
    })
  );
  expect(approvalQueue(rows).map((item) => item.id)).toStrictEqual(['4', '1', '2', '0', '3']);
});

test('omits the unrestricted directory filter and leaves accounts without methods unclassified', () => {
  expect(recipeIdsForUserType('all')).toBeUndefined();
  expect(isMobileAppUser([])).toBe(false);
});
