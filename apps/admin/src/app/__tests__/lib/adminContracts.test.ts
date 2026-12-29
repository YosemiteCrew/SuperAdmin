import { eventsToCsv } from '@/app/features/audit/csv';
import { parseConsentSubmission } from '@/app/features/consent/intake';
import { usersToCsv } from '@/app/features/users/usersCsv';

import { audit, consent, users } from '../../../../tests/contracts.json';

test('normalizes the mobile consent record and preserves category order', () => {
  expect(parseConsentSubmission(consent.input, consent.agent)).toStrictEqual(consent.expected);
});

test('keeps the user download columns and exact formatting', () => {
  const rows = users.rows.map(([email, methods, tenants, joined, userId]) => ({
    email,
    methods,
    tenants,
    joined,
    userId,
  }));
  expect(usersToCsv(rows)).toBe(users.expected);
});

test('keeps the audit download columns and exact formatting', () => {
  const [timestamp, , actorEmail, , targetLabel, targetId] = audit.rows[0];
  expect(
    eventsToCsv([
      {
        id: 'event',
        actorId: 'actor',
        at: Date.parse(timestamp),
        action: 'user.delete',
        targetType: 'user',
        actorEmail,
        targetLabel,
        targetId,
      },
    ])
  ).toBe(audit.expected);
});
