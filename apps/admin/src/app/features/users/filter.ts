import { userFilter, userMethods } from '@/app/lib/native';

export { isMobileAppUser } from '@/app/lib/native';

/**
 * Splits the directory by how an account signs in, which on this deployment is
 * a clean proxy for which product the person uses:
 *
 * - the **mobile app** signs pet parents in with a one-time code (passwordless)
 *   or a social provider (thirdparty);
 * - the **business web app** signs practices in with email + password.
 *
 * Measured against the live core on 2026-08-22: 55 emailpassword + 59
 * passwordless/thirdparty = 114 total, with no account in both halves, so the
 * two filters partition the directory rather than overlapping.
 *
 * The filtering is done by the SuperTokens core via `includeRecipeIds`, not in
 * this process — filtering a page after it was fetched would silently shrink
 * pages and corrupt the cursor.
 */
export const USER_TYPE_FILTERS = ['all', 'mobile', 'business'] as const;

export type UserTypeFilter = (typeof USER_TYPE_FILTERS)[number];

export const DEFAULT_USER_TYPE_FILTER: UserTypeFilter = 'all';

export const USER_TYPE_META: Readonly<
  Record<UserTypeFilter, { label: string; hint: string; noun: string }>
> = {
  all: { label: 'All', hint: 'Every account in the directory', noun: 'users' },
  mobile: {
    label: 'Mobile app users',
    hint: 'Signs in with a one-time code or a social provider',
    noun: 'mobile app users',
  },
  business: {
    label: 'Business users',
    hint: 'Signs in with email and password',
    noun: 'business users',
  },
};

/**
 * What a SuperTokens recipe id is called on screen.
 *
 * Not keyed by a union: this panel does not enumerate the core's recipes (see
 * the note on the sign-in methods table), so a recipe configured later must
 * still render. `describeRecipeId` falls back to the raw id for exactly that
 * case - an unknown method is worth showing badly rather than not at all.
 */
export const RECIPE_ID_LABELS: Readonly<Record<string, string>> = {
  emailpassword: 'Email and password',
  thirdparty: 'Social sign-in',
  passwordless: 'One-time code',
};

export function describeRecipeId(recipeId: string): string {
  return RECIPE_ID_LABELS[recipeId] ?? recipeId;
}

export function parseUserTypeFilter(value: string | undefined): UserTypeFilter {
  return userFilter(value ?? '');
}

export function recipeIdsForUserType(filter: UserTypeFilter): string[] | undefined {
  return userMethods(filter) ?? undefined;
}
