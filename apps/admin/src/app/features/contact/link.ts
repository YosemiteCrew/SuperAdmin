import 'server-only';

import supertokens from 'supertokens-node';

import { DEFAULT_TENANT_ID } from '@/app/constants';
import { contactLinked, contactLookups, contactSelect } from '@/app/lib/native';

export interface LinkedAccount {
  userId: string;
  signedUpAt: number;
}

/**
 * Resolves which of the given contact emails belong to signed-up accounts,
 * computed at read time so a signup that happened AFTER the contact is always
 * reflected. A lookup failure for one email simply omits it (the request still
 * renders as an un-linked prospect).
 */
export async function linkEmailsToAccounts(emails: string[]): Promise<Map<string, LinkedAccount>> {
  const normalized = Array.from(emails.map((e) => e.toLowerCase()));
  const ids = new Map<string, number>();
  const keys = normalized.map((value) => {
    const key = ids.get(value) ?? ids.size;
    ids.set(value, key);
    return key;
  });
  // Map uses SameValueZero, whereas the provider comparison uses strict equality.
  const candidateKey = (value: string) => (Number.isNaN(value) ? undefined : ids.get(value));
  const order = contactLookups(keys);
  const entries = await Promise.all(
    order.map(async (index): Promise<LinkedAccount | null> => {
      const email = normalized[index];
      try {
        const users = await supertokens.listUsersByAccountInfo(DEFAULT_TENANT_ID, { email });
        let match: (typeof users)[number] | undefined;
        let account: LinkedAccount | null = null;
        contactSelect(
          keys[index],
          (matches) => {
            match = users.find((user) =>
              user.emails.some((e) => matches(candidateKey(e.toLowerCase())))
            );
            return Boolean(match);
          },
          () => {
            account = { userId: match!.id, signedUpAt: match!.timeJoined };
          }
        );
        return account;
      } catch {
        return null;
      }
    })
  );

  const map = new Map<string, LinkedAccount>();
  for (const position of contactLinked(entries.map((entry) => entry !== null))) {
    map.set(normalized[order[position]], entries[position]!);
  }
  return map;
}
