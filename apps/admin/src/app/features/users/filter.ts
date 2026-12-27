import directory from './directory-labels.json';
import { dashboardMethods, userFilter, userMethods } from '@/app/lib/native';
import { displayLabel } from '@/app/lib/utils';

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
> = directory.filters;

/**
 * What a SuperTokens recipe id is called on screen.
 *
 * Not keyed by a union: this panel does not enumerate the core's recipes (see
 * the note on the sign-in methods table), so a recipe configured later must
 * still render. `describeRecipeId` falls back to the raw id for exactly that
 * case - an unknown method is worth showing badly rather than not at all.
 */
export const RECIPE_ID_LABELS: Readonly<Record<string, string>> = Object.fromEntries(
  directory.recipes.map(({ id, label }) => [id, label])
);

export function describeRecipeId(recipeId: string): string {
  return displayLabel(RECIPE_ID_LABELS, recipeId);
}

export function describeLoginMethods(methods: readonly { recipeId: string }[]): string[] {
  const ids = methods.map((method) => method.recipeId);
  return dashboardMethods(ids).map((index) => describeRecipeId(ids[index]));
}

export function parseUserTypeFilter(value: string | undefined): UserTypeFilter {
  return userFilter(value ?? '');
}

export function recipeIdsForUserType(filter: UserTypeFilter): string[] | undefined {
  return userMethods(filter) ?? undefined;
}
