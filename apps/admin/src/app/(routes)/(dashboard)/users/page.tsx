import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';
import supertokens from 'supertokens-node';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { DEFAULT_PAGE_SIZE } from '@/app/constants';
import { formatAccountTime } from '@/app/lib/serverTime';
import { canOfferUserDeletion } from '@/app/features/users/bootstrap';
import {
  DEFAULT_USER_TYPE_FILTER,
  USER_TYPE_FILTERS,
  USER_TYPE_META,
  describeLoginMethods,
  parseUserTypeFilter,
  recipeIdsForUserType,
} from '@/app/features/users/filter';
import {
  accountState,
  userAvatar,
  userDirectory,
  userDirectoryLinks,
  userListPage,
  userRowDisplay,
} from '@/app/lib/native';
import { scalarSearchParam, type SearchParam } from '@/app/lib/searchParams';

import { ExportUsersButton } from './ExportUsersButton';
import { UsersTable, type UserRow } from './UsersTable';

export const metadata: Metadata = {
  title: 'Users',
};

const DEFAULT_TENANT = 'public';

type SearchParams = {
  search?: SearchParam;
  cursor?: SearchParam;
  type?: SearchParam;
};

export default async function UsersPage({
  searchParams,
}: Readonly<{ searchParams: Promise<SearchParams> }>) {
  ensureSuperTokensInit();
  const { userId: callerId } = await requireSuperAdmin('page');

  const { search, cursor, type } = await searchParams;
  const trimmedSearch = (scalarSearchParam(search) ?? '').trim();
  const cursorValue = scalarSearchParam(cursor);
  const typeFilter = parseUserTypeFilter(scalarSearchParam(type));

  const directory = userDirectory(
    Boolean(trimmedSearch),
    Boolean(cursorValue),
    typeFilter !== DEFAULT_USER_TYPE_FILTER
  );

  const { users, nextPaginationToken } = await supertokens.getUsersNewestFirst({
    tenantId: DEFAULT_TENANT,
    limit: DEFAULT_PAGE_SIZE,
    paginationToken: cursorValue,
    includeRecipeIds: recipeIdsForUserType(typeFilter),
    query: directory.search ? { email: trimmedSearch } : undefined,
  });

  const userRows: UserRow[] = await Promise.all(
    users.map(async (user) => {
      let lastSignInAt = 0;
      let disabled = false;
      const primaryEmail = user.emails[0] ?? '—';
      try {
        const { metadata } = await UserMetadataNode.getUserMetadata(user.id);
        if (typeof metadata.lastSignInAt === 'number') {
          lastSignInAt = metadata.lastSignInAt;
        }
        disabled = accountState('page', { disabledAt: metadata.disabledAt }, false) === 'blocked';
      } catch {
        /* metadata read should never block list rendering */
      }
      const id = user.id;
      const extraEmailCount = Math.max(user.emails.length - 1, 0);
      const methods = describeLoginMethods(user.loginMethods).join(', ');
      const tenants = user.tenantIds.join(', ') || DEFAULT_TENANT;
      const displayId = user.id;
      const { truncateAt, joined, title } = userRowDisplay(displayId.length, Boolean(lastSignInAt));
      return {
        id,
        primaryEmail,
        avatar: userAvatar(id, primaryEmail),
        extraEmailCount,
        methods,
        tenants,
        shortId: truncateAt === null ? displayId : `${displayId.slice(0, truncateAt)}…`,
        lastSeen: joined
          ? `Joined ${formatAccountTime(user.timeJoined)}`
          : formatAccountTime(lastSignInAt),
        lastSeenTitle: title,
        disabled,
        canDelete: canOfferUserDeletion(user, callerId),
      };
    })
  );

  const links = userDirectoryLinks(trimmedSearch, cursorValue, typeFilter, nextPaginationToken);
  let contents: React.ReactElement | string;
  if (users.length === 0) {
    const noun = USER_TYPE_META[typeFilter].noun;
    contents = directory.search ? `No ${noun} matched “${trimmedSearch}”.` : `No ${noun} yet.`;
  } else {
    contents = <UsersTable key={links.current} rows={userRows} />;
  }

  return userListPage(
    createElement,
    Link,
    {
      filter: typeFilter,
      keepType: directory.keepType,
      tabs: USER_TYPE_FILTERS.map((key) => ({
        key,
        href: links.tabs[key],
        hint: USER_TYPE_META[key].hint,
        label: USER_TYPE_META[key].label,
      })),
      clear: links.clear,
      first: links.first,
      next: links.next,
      count: users.length,
    },
    <ExportUsersButton />,
    <input
      type="search"
      name="search"
      defaultValue={trimmedSearch}
      placeholder="Search by email"
      className="h-10 w-full rounded-xl border border-[color:var(--hairline)] bg-[var(--field-bg)] px-4 text-[13.5px] text-[color:var(--ink)] outline-none transition-colors placeholder:text-[color:var(--ink-faint)] focus:border-[color:var(--blue)]"
      aria-label="Search users by email"
    />,
    contents
  );
}
