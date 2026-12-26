import type { Metadata } from 'next';
import Link from 'next/link';
import supertokens from 'supertokens-node';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { DEFAULT_PAGE_SIZE } from '@/app/constants';
import { canOfferUserDeletion } from '@/app/features/users/bootstrap';
import {
  DEFAULT_USER_TYPE_FILTER,
  USER_TYPE_FILTERS,
  USER_TYPE_META,
  type UserTypeFilter,
  describeRecipeId,
  parseUserTypeFilter,
  recipeIdsForUserType,
} from '@/app/features/users/filter';
import { userDirectory, userRowDisplay } from '@/app/lib/native';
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

function formatDateTime(ms: number): string {
  return new Date(ms).toLocaleString('en-US', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  });
}

function buildHref(
  fields: ReturnType<typeof userDirectory>['current'],
  search: string,
  type: UserTypeFilter,
  cursor = ''
): string {
  const values = { search, cursor, type };
  const qs = new URLSearchParams();
  for (const field of fields) qs.set(field, values[field]);
  const query = qs.toString();
  return query ? `/users?${query}` : '/users';
}

/**
 * Switching the filter deliberately drops `cursor`: a pagination token is only
 * meaningful within the result set it came from, so carrying it across a filter
 * change would resume at an offset that no longer exists.
 */
function UserTypeTabs({ active, search }: Readonly<{ active: UserTypeFilter; search: string }>) {
  return (
    <nav className="flex flex-wrap gap-2" aria-label="Filter users by sign-in method">
      {USER_TYPE_FILTERS.map((key) => {
        const isActive = key === active;
        const tab = userDirectory(Boolean(search), false, key !== DEFAULT_USER_TYPE_FILTER);
        return (
          <Link
            key={key}
            href={buildHref(tab.current, search, key)}
            aria-current={isActive ? 'page' : undefined}
            title={USER_TYPE_META[key].hint}
            className={
              isActive
                ? 'inline-flex items-center gap-2 rounded-full border border-btn bg-btn px-3.5 py-1.5 text-sm font-medium text-btn-ink'
                : 'inline-flex items-center gap-2 rounded-full border border-line bg-surface px-3.5 py-1.5 text-sm font-medium text-ink-2 transition-colors hover:bg-raised'
            }
          >
            {USER_TYPE_META[key].label}
          </Link>
        );
      })}
    </nav>
  );
}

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
      let lastSignInAt: number | null = null;
      let disabled = false;
      const primaryEmail = user.emails[0] ?? '—';
      try {
        const { metadata } = await UserMetadataNode.getUserMetadata(user.id);
        if (typeof metadata.lastSignInAt === 'number') {
          lastSignInAt = metadata.lastSignInAt;
        }
        disabled = typeof metadata.disabledAt === 'number';
      } catch {
        /* metadata read should never block list rendering */
      }
      const id = user.id;
      const extraEmailCount = Math.max(user.emails.length - 1, 0);
      const methods = Array.from(new Set(user.loginMethods.map((m) => m.recipeId)))
        .map(describeRecipeId)
        .join(', ');
      const tenants = user.tenantIds.join(', ') || DEFAULT_TENANT;
      const displayId = user.id;
      const { truncateAt, joined, title } = userRowDisplay(displayId.length, Boolean(lastSignInAt));
      return {
        id,
        primaryEmail,
        extraEmailCount,
        methods,
        tenants,
        shortId: truncateAt === null ? displayId : `${displayId.slice(0, truncateAt)}…`,
        lastSeen: joined
          ? `Joined ${formatDateTime(user.timeJoined)}`
          : formatDateTime(lastSignInAt!),
        lastSeenTitle: title,
        disabled,
        canDelete: canOfferUserDeletion(user, callerId),
      };
    })
  );

  return (
    <div className="flex flex-col gap-[22px]">
      <header className="flex flex-col gap-3 sm:flex-row sm:items-end sm:justify-between">
        <div className="flex flex-col gap-[3px]">
          <h1
            className="text-[26px] font-normal tracking-[-0.015em] text-[color:var(--ink)]"
            style={{ fontFamily: 'var(--font-serif-display)' }}
          >
            Users
          </h1>
          <p className="text-[13.5px] text-[color:var(--ink-muted)]">
            Manage everyone with access to your Yosemite Crew account.
          </p>
        </div>
        <ExportUsersButton />
      </header>

      <UserTypeTabs active={typeFilter} search={trimmedSearch} />

      <form action="/users" method="get" className="flex w-full max-w-xl items-center gap-[10px]">
        {directory.keepType ? <input type="hidden" name="type" value={typeFilter} /> : null}
        <input
          type="search"
          name="search"
          defaultValue={trimmedSearch}
          placeholder="Search by email"
          className="h-10 w-full rounded-xl border border-[color:var(--hairline)] bg-[var(--field-bg)] px-4 text-[13.5px] text-[color:var(--ink)] outline-none transition-colors placeholder:text-[color:var(--ink-faint)] focus:border-[color:var(--blue)]"
          aria-label="Search users by email"
        />
        <button
          type="submit"
          className="yc-primary-button inline-flex h-10 min-w-[6.5rem] items-center justify-center rounded-full bg-[var(--btn)] px-5 text-[13.5px] font-semibold text-[color:var(--btn-ink)]"
        >
          <span>Search</span>
        </button>
        {directory.clear ? (
          <Link
            href={buildHref(directory.clear, trimmedSearch, typeFilter)}
            className="inline-flex h-10 min-w-[5.5rem] items-center justify-center rounded-full border border-[color:var(--divider)] px-5 text-[13px] font-semibold text-[color:var(--ink)] transition-colors hover:bg-[var(--surface-soft)]"
          >
            Clear
          </Link>
        ) : null}
      </form>

      {users.length === 0 ? (
        <div className="rounded-[18px] border border-[color:var(--hairline)] bg-[var(--screen)] p-10 text-center text-[13.5px] text-[color:var(--ink-muted)] shadow-[0_1px_2px_var(--sh03),0_8px_22px_var(--sh05)]">
          {directory.search
            ? `No ${USER_TYPE_META[typeFilter].noun} matched “${trimmedSearch}”.`
            : `No ${USER_TYPE_META[typeFilter].noun} yet.`}
        </div>
      ) : (
        <UsersTable
          key={buildHref(directory.current, trimmedSearch, typeFilter, cursorValue)}
          rows={userRows}
        />
      )}

      <nav
        className="flex items-center justify-between text-[12.5px] text-[color:var(--ink-muted)]"
        aria-label="Pagination"
      >
        <span>
          Showing {users.length} {users.length === 1 ? 'user' : 'users'}
        </span>
        <div className="flex items-center gap-[10px]">
          {directory.first ? (
            <Link
              href={buildHref(directory.first, trimmedSearch, typeFilter)}
              className="inline-flex h-8 items-center rounded-full border border-[color:var(--divider)] px-[14px] font-semibold text-[color:var(--ink)] transition-colors hover:bg-[var(--surface-soft)]"
            >
              ← First page
            </Link>
          ) : null}
          {nextPaginationToken ? (
            <Link
              href={buildHref(directory.next, trimmedSearch, typeFilter, nextPaginationToken)}
              className="inline-flex h-8 items-center rounded-full bg-[var(--btn)] px-[14px] font-semibold text-[color:var(--btn-ink)] transition-opacity hover:opacity-90"
            >
              Next →
            </Link>
          ) : null}
        </div>
      </nav>
    </div>
  );
}
