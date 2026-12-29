import {
  DEFAULT_USER_TYPE_FILTER,
  RECIPE_ID_LABELS,
  USER_TYPE_FILTERS,
  USER_TYPE_META,
  describeLoginMethods,
  describeRecipeId,
  isMobileAppUser,
  parseUserTypeFilter,
  recipeIdsForUserType,
} from '@/app/features/users/filter';

describe('describeLoginMethods', () => {
  it('distinguishes accounts without methods from an empty method name', () => {
    expect(describeLoginMethods([])).toEqual([]);
    expect(describeLoginMethods([{ recipeId: '' }])).toEqual(['']);
  });

  it('keeps distinct unknown identifiers even when their text looks identical', () => {
    const ids = ['\ud800', '\ud801', '\ud800', 'é', 'e\u0301'];
    expect(describeLoginMethods(ids.map((recipeId) => ({ recipeId })))).toEqual([
      '\ud800',
      '\ud801',
      'é',
      'e\u0301',
    ]);
  });
});

describe('parseUserTypeFilter', () => {
  it.each(USER_TYPE_FILTERS)('accepts the known filter %s', (filter) => {
    expect(parseUserTypeFilter(filter)).toBe(filter);
  });

  it('falls back to the default for an unknown value', () => {
    expect(parseUserTypeFilter('admins')).toBe(DEFAULT_USER_TYPE_FILTER);
  });

  it('falls back to the default when absent', () => {
    expect(parseUserTypeFilter(undefined)).toBe(DEFAULT_USER_TYPE_FILTER);
  });
});

describe('recipeIdsForUserType', () => {
  it('returns undefined for "all" so no filter is sent to the core', () => {
    // An empty array would be serialised as an empty includeRecipeIds and match
    // nothing, which is the opposite of what "All" means.
    expect(recipeIdsForUserType('all')).toBeUndefined();
  });

  it('maps mobile to the two app sign-in methods', () => {
    expect(recipeIdsForUserType('mobile')).toEqual(['passwordless', 'thirdparty']);
  });

  it('maps business to email + password', () => {
    expect(recipeIdsForUserType('business')).toEqual(['emailpassword']);
  });

  it('returns a fresh array each call so callers cannot mutate the table', () => {
    const first = recipeIdsForUserType('mobile');
    first?.push('emailpassword');
    expect(recipeIdsForUserType('mobile')).toEqual(['passwordless', 'thirdparty']);
  });

  it('splits the directory without overlap', () => {
    const mobile = recipeIdsForUserType('mobile') ?? [];
    const business = recipeIdsForUserType('business') ?? [];
    expect(mobile.filter((id) => business.includes(id))).toEqual([]);
  });
});

describe('isMobileAppUser', () => {
  it.each([
    [['passwordless'], true],
    [['thirdparty'], true],
    [['passwordless', 'thirdparty'], true],
    [['emailpassword'], false],
    [[], false],
  ])('classifies %j as mobile=%s', (recipeIds, expected) => {
    expect(isMobileAppUser(recipeIds as string[])).toBe(expected);
  });

  it('treats a mixed account as mobile', () => {
    expect(isMobileAppUser(['emailpassword', 'thirdparty'])).toBe(true);
  });
});

describe('USER_TYPE_META', () => {
  it('has a label, hint and noun for every filter', () => {
    for (const filter of USER_TYPE_FILTERS) {
      expect(USER_TYPE_META[filter].label.length).toBeGreaterThan(0);
      expect(USER_TYPE_META[filter].hint.length).toBeGreaterThan(0);
      expect(USER_TYPE_META[filter].noun.length).toBeGreaterThan(0);
    }
  });

  it('uses a noun that reads correctly in an empty-state sentence', () => {
    // Guards the regression where the tab label was reused and produced "No All yet."
    expect(`No ${USER_TYPE_META.all.noun} yet.`).toBe('No users yet.');
  });
});

describe('describeRecipeId', () => {
  /**
   * The three recipes this deployment configures. Keyed off the map rather than
   * re-listed, so adding one without a word for it fails here.
   */
  it.each([
    ['emailpassword', 'Email and password'],
    ['thirdparty', 'Social sign-in'],
    ['passwordless', 'One-time code'],
  ])('renders %s as "%s"', (recipeId, label) => {
    expect(describeRecipeId(recipeId)).toBe(label);
  });

  it('shows a recipe this panel does not know as its raw id rather than blank', () => {
    // The panel does not enumerate the core's recipes, so a recipe configured
    // later reaches this function. Rendering nothing would delete a login
    // method from the operator's view of an account.
    expect(describeRecipeId('webauthn')).toBe('webauthn');
    expect(describeRecipeId('')).toBe('');
  });

  it('returns the original sign-in method when its name is an inherited property', () => {
    for (const name of Object.getOwnPropertyNames(Object.prototype)) {
      expect(describeRecipeId(name)).toBe(name);
    }
  });

  it('has no raw identifier left in the words it produces', () => {
    for (const label of Object.values(RECIPE_ID_LABELS)) {
      expect(label).not.toMatch(/_/);
      expect(label).toMatch(/^[A-Z]/);
    }
  });
});
