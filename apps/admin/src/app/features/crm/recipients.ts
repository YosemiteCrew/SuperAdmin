import 'server-only';

import SuperTokens from 'supertokens-node';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import {
  recipientsFirstEmail,
  recipientsPage,
  recipientsRequireRoles,
  recipientsUnique,
  recipientsUseRoles,
} from '@/app/lib/native';

export type RecipientAudience = 'all' | 'admins';

/**
 * Emails of the accounts actually holding the super-admin role.
 *
 * Resolved from the role directory, never from a user listing: the audience is a
 * promise to the operator that "Super-admins only" reaches nobody else, so it
 * must be derived from the same source that grants the privilege. Reading a page
 * of users instead is what shipped in #101 - the admin population being small
 * does not make the first page of ALL users an admin list, it just makes the
 * mistake invisible until it reaches a customer's inbox.
 *
 * Throws rather than degrading if the role lookup is not OK: callers turn that
 * into a visible error, so an unresolvable admin list cancels the send instead
 * of quietly broadcasting to a wider or empty audience.
 */
async function fetchAdminEmails(): Promise<string[]> {
  const roleHolders = await UserRolesNode.getUsersThatHaveRole(DEFAULT_TENANT_ID, SUPERADMIN_ROLE);
  recipientsRequireRoles(roleHolders.status);

  const emails = await Promise.all(
    roleHolders.users.map(async (id) => {
      const user = await SuperTokens.getUser(id);
      return recipientsFirstEmail('admins', (index) => user?.emails[index]);
    })
  );
  return recipientsUnique(emails);
}

/**
 * Resolves the email list for a campaign audience or contact sync. The all-users
 * audience walks the full pagination; the admins audience comes from the role
 * directory.
 */
export async function fetchRecipientEmails(audience: RecipientAudience): Promise<string[]> {
  if (recipientsUseRoles(audience)) {
    return fetchAdminEmails();
  }

  const emails: (string | undefined)[] = [];
  let request = recipientsPage(DEFAULT_TENANT_ID);
  while (request) {
    const page = await SuperTokens.getUsersOldestFirst(request);
    for (const u of page.users) {
      emails.push(recipientsFirstEmail('all', (index) => u.emails[index]));
    }
    request = recipientsPage(DEFAULT_TENANT_ID, page.nextPaginationToken);
  }

  return recipientsUnique(emails);
}
