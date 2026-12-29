import { approvalQueue, waitingLabel } from '@/app/features/organizations/approvals';
import type { SuperAdminOrganization } from '@/app/features/organizations/types';

function org(
  id: string,
  createdAt: string,
  flags: Partial<Pick<SuperAdminOrganization, 'isVerified' | 'isActive'>> = {}
): SuperAdminOrganization {
  return {
    id,
    name: id,
    type: 'HOSPITAL',
    isVerified: false,
    isActive: true,
    memberCount: 1,
    createdAt,
    ...flags,
  };
}

describe('approvalQueue', () => {
  it('keeps only businesses waiting for verification, oldest first', () => {
    const queue = approvalQueue([
      org('newest', '2026-09-20T00:00:00.000Z'),
      org('verified', '2026-01-01T00:00:00.000Z', { isVerified: true }),
      org('suspended', '2026-01-02T00:00:00.000Z', { isActive: false }),
      org('oldest', '2026-09-01T00:00:00.000Z'),
    ]);

    expect(queue.map((o) => o.id)).toEqual(['oldest', 'newest']);
  });

  it('puts a business with an unreadable date last instead of first', () => {
    const queue = approvalQueue([
      org('unknown', 'not a date'),
      org('dated', '2026-09-01T00:00:00.000Z'),
    ]);

    expect(queue.map((o) => o.id)).toEqual(['dated', 'unknown']);
  });

  it('uses the original objects, stable ties and an unreadable date at the end', () => {
    const first = org('first', '2026-01-01T10:00:00+02:00');
    const second = org('second', '2026-01-01T08:00:00Z');
    const unknown = org('unknown', 'invalid');
    const rows = [unknown, first, second, first];
    const queue = approvalQueue(rows);
    expect(queue).toHaveLength(4);
    expect(queue[0]).toBe(first);
    expect(queue[1]).toBe(second);
    expect(queue[2]).toBe(first);
    expect(queue[3]).toBe(unknown);
    expect(rows[0]).toBe(unknown);
  });

  it('reads dates only for eligible businesses and stops at the first failure', () => {
    const readDate = jest.fn(() => '2026-01-01T00:00:00Z');
    const verified = org('verified', '', { isVerified: true });
    const suspended = org('suspended', '', { isActive: false });
    const pending = org('pending', '');
    const last = org('last', '');
    for (const row of [verified, suspended, last])
      Object.defineProperty(row, 'createdAt', { get: readDate });
    const missing = new Error('Date unavailable');
    Object.defineProperty(pending, 'createdAt', {
      get() {
        throw missing;
      },
    });
    expect(() => approvalQueue([verified, suspended, pending, last])).toThrow(missing);
    expect(readDate).not.toHaveBeenCalled();
  });
});

describe('waitingLabel', () => {
  const now = Date.parse('2026-09-29T12:00:00.000Z');

  it.each([
    ['2026-09-29T08:00:00.000Z', 'Waiting less than a day'],
    ['2026-09-28T16:40:00.000Z', 'Waiting less than a day'],
    ['2026-09-28T11:00:00.000Z', 'Waiting 1 day'],
    ['2026-09-12T12:00:00.000Z', 'Waiting 17 days'],
    ['2026-10-01T00:00:00.000Z', 'Waiting less than a day'],
    ['not a date', 'Waiting'],
  ])('reads %s as "%s"', (createdAt, expected) => {
    expect(waitingLabel(createdAt, now)).toBe(expected);
  });
});
