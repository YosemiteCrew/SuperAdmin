import { fireEvent, render, screen, within } from '@testing-library/react';
import { accountState } from '@/app/lib/native';

jest.mock('@/app/lib/native', () => {
  const native = jest.requireActual<typeof import('@/app/lib/native')>('@/app/lib/native');
  return { ...native, accountState: jest.fn(native.accountState) };
});

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: (...a: unknown[]) => requireSuperAdminMock(...a),
}));

const getUsersNewestFirstMock = jest.fn();
jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: { getUsersNewestFirst: (...a: unknown[]) => getUsersNewestFirstMock(...a) },
}));

const getUserMetadataMock = jest.fn();
jest.mock('supertokens-node/recipe/usermetadata', () => ({
  __esModule: true,
  default: { getUserMetadata: (id: string) => getUserMetadataMock(id) },
}));

jest.mock('@/app/features/users/bootstrap', () => ({
  canOfferUserDeletion: jest.fn(() => false),
}));

// The export button and the table each import a server-action module, and those
// pull `next/cache` into a jsdom worker with no TextEncoder. Stubbed at the
// action modules rather than at the components, so the real UsersTable renders:
// the methods column is the thing under test and it lives there.
jest.mock('@/app/(routes)/(dashboard)/users/actions', () => ({
  exportUsersAction: jest.fn(),
}));

jest.mock('@/app/(routes)/(dashboard)/users/bulkActions', () => ({
  bulkDisableUsersAction: jest.fn(),
  bulkEnableUsersAction: jest.fn(),
  bulkDeleteUsersAction: jest.fn(),
}));

import { canOfferUserDeletion } from '@/app/features/users/bootstrap';

type PageSearchParams = Record<string, string | string[] | undefined>;

async function page(searchParams: PageSearchParams = {}) {
  const mod = await import('@/app/(routes)/(dashboard)/users/page');
  return mod.default({ searchParams: Promise.resolve(searchParams) });
}

async function renderPage(searchParams: PageSearchParams = {}) {
  render(await page(searchParams));
}

function user(recipeIds: string[], id = 'u-1') {
  return {
    id,
    emails: ['user@example.com'],
    loginMethods: recipeIds.map((recipeId) => ({ recipeId })),
    tenantIds: ['public'],
    timeJoined: 1_700_000_000_000,
  };
}

beforeEach(() => {
  jest.clearAllMocks();
  getUserMetadataMock.mockResolvedValue({ metadata: {} });
  requireSuperAdminMock.mockResolvedValue({ userId: 'admin-1' });
});

describe('UsersPage', () => {
  it('renders the directory heading and keeps the sign-in filter on search', async () => {
    getUsersNewestFirstMock.mockResolvedValue({
      users: [user(['passwordless'])],
      nextPaginationToken: 'next',
    });
    await renderPage({ search: ' member ', cursor: 'old', type: 'mobile' });
    expect(screen.getByRole('heading', { name: 'Users', level: 1 })).toBeVisible();
    expect(screen.getByRole('button', { name: 'Export CSV' })).toBeEnabled();
    const tabs = within(screen.getByRole('navigation', { name: 'Filter users by sign-in method' }));
    expect(tabs.getAllByRole('link').map((link) => link.getAttribute('aria-current'))).toEqual([
      null,
      'page',
      null,
    ]);
    expect(tabs.getByRole('link', { name: 'Mobile app users' })).toHaveAttribute(
      'title',
      'Signs in with a one-time code or a social provider'
    );
    const search = screen.getByRole('searchbox', { name: 'Search users by email' });
    expect(search).toHaveValue('member');
    const form = search.closest('form');
    expect(form).toHaveAttribute('action', '/users');
    expect(form).toHaveAttribute('method', 'get');
    expect(form?.elements.namedItem('type')).toHaveValue('mobile');
    expect(screen.getByRole('button', { name: 'Search' })).toHaveAttribute('type', 'submit');
    const pager = within(screen.getByRole('navigation', { name: 'Pagination' }));
    expect(pager.getByText('Showing 1 user')).toBeVisible();
    expect(pager.getAllByRole('link').map((link) => link.textContent)).toEqual([
      '← First page',
      'Next →',
    ]);
    expect(screen.getByRole('table')).toBeVisible();
  });

  it('keeps an empty unfiltered directory searchable without page destinations', async () => {
    getUsersNewestFirstMock.mockResolvedValue({ users: [], nextPaginationToken: undefined });
    await renderPage();
    expect(screen.getByText('No users yet.')).toBeVisible();
    const search = screen.getByRole('searchbox');
    expect(search.closest('form')?.elements.namedItem('type')).toBeNull();
    expect(screen.getByRole('link', { name: 'All' })).toHaveAttribute('aria-current', 'page');
    const pager = within(screen.getByRole('navigation', { name: 'Pagination' }));
    expect(pager.getByText('Showing 0 users')).toBeVisible();
    expect(pager.queryByRole('link')).toBeNull();
    expect(screen.queryByRole('table')).toBeNull();
  });

  /**
   * The column joined raw SuperTokens recipe ids, so the directory read
   * `emailpassword` for every business account. The page is where the mapping
   * happens - UsersTable receives a prepared string - so this is the only place
   * it can be asserted end to end.
   */
  it('names known recipes in words', async () => {
    getUsersNewestFirstMock.mockResolvedValue({
      users: [user(['emailpassword', 'passwordless'])],
      nextPaginationToken: undefined,
    });

    await renderPage();

    expect(screen.getByText('Email and password, One-time code')).toBeInTheDocument();
    expect(screen.queryByText(/emailpassword/)).not.toBeInTheDocument();
  });

  it('groups by the original method before displaying matching labels', async () => {
    getUsersNewestFirstMock.mockResolvedValue({
      users: [user(['passwordless', 'thirdparty', 'passwordless', 'Social sign-in'])],
      nextPaginationToken: undefined,
    });

    await renderPage();

    expect(screen.getByText('One-time code, Social sign-in, Social sign-in')).toBeInTheDocument();
  });

  it('labels the join time as such when no sign-in has been recorded', async () => {
    getUsersNewestFirstMock.mockResolvedValue({
      users: [user(['emailpassword'])],
      nextPaginationToken: undefined,
    });

    await renderPage();

    expect(screen.getByText(/^Joined /)).toBeInTheDocument();
  });

  it('shows a recipe it does not know as its raw id', async () => {
    getUsersNewestFirstMock.mockResolvedValue({
      users: [user(['webauthn'])],
      nextPaginationToken: undefined,
    });

    await renderPage();

    expect(screen.getByText('webauthn')).toBeInTheDocument();
  });

  it('clears the selection when navigation changes the result set', async () => {
    getUsersNewestFirstMock.mockResolvedValueOnce({
      users: [user(['emailpassword'])],
      nextPaginationToken: 'next-page',
    });
    const view = render(await page());
    fireEvent.click(screen.getByRole('checkbox', { name: /select all users/i }));
    expect(screen.getByText('1 user selected')).toBeInTheDocument();

    getUsersNewestFirstMock.mockResolvedValueOnce({
      users: [user(['emailpassword'], 'u-2')],
      nextPaginationToken: undefined,
    });
    view.rerender(await page({ cursor: 'next-page' }));

    expect(screen.queryByText(/selected/)).not.toBeInTheDocument();
  });

  it('keeps the account type while clearing a search or moving between pages', async () => {
    getUsersNewestFirstMock.mockResolvedValue({ users: [], nextPaginationToken: 'next+page' });
    const search = 'alex+one@example.test';

    await renderPage({ search: `  ${search}  `, type: 'mobile', cursor: 'current' });

    expect(getUsersNewestFirstMock).toHaveBeenCalledWith(
      expect.objectContaining({
        includeRecipeIds: ['passwordless', 'thirdparty'],
        query: { email: search },
        paginationToken: 'current',
      })
    );
    expect(screen.getByDisplayValue('mobile')).toHaveAttribute('name', 'type');
    expect(screen.getByRole('searchbox')).toHaveValue(search);
    expect(screen.getByText(`No mobile app users matched “${search}”.`)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Clear' })).toHaveAttribute(
      'href',
      '/users?type=mobile'
    );
    const query = '/users?search=alex%2Bone%40example.test';
    expect(screen.getByRole('link', { name: '← First page' })).toHaveAttribute(
      'href',
      `${query}&type=mobile`
    );
    expect(screen.getByRole('link', { name: 'Next →' })).toHaveAttribute(
      'href',
      `${query}&cursor=next%2Bpage&type=mobile`
    );
    expect(screen.getByRole('link', { name: 'Business users' })).toHaveAttribute(
      'href',
      `${query}&type=business`
    );
  });

  it('keeps a failed metadata lookup separate from a disabled account with a sign-in', async () => {
    const id = '123456789012345';
    getUsersNewestFirstMock.mockResolvedValue({
      users: [{ ...user([], id), emails: [], tenantIds: [] }, user(['passwordless'], 'second')],
    });
    const lastSignInAt = 1_725_000_000_000;
    getUserMetadataMock.mockRejectedValueOnce(new Error('unavailable')).mockResolvedValueOnce({
      metadata: { lastSignInAt, disabledAt: 0 },
    });

    await renderPage();

    const first = within(screen.getByRole('row', { name: /12345678901234…/ }));
    expect(first.getByRole('link', { name: '—' })).toHaveAttribute('href', `/users/${id}`);
    expect(first.getByText('public')).toBeInTheDocument();
    expect(first.getByText(/^Joined /)).toBeInTheDocument();
    expect(first.queryByText('Disabled')).not.toBeInTheDocument();
    const second = within(screen.getByRole('row', { name: /user@example.com/ }));
    expect(second.getByText('Disabled')).toBeInTheDocument();
    expect(second.getByTitle('Last sign-in')).toHaveTextContent(
      new Date(lastSignInAt).toLocaleString('en-US', {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
        hour: 'numeric',
        minute: '2-digit',
      })
    );
  });

  it('keeps status decisions separate when account details arrive out of order', async () => {
    const first = { ...user([], 'first'), emails: ['first@example.test'] };
    const second = { ...user([], 'second'), emails: ['second@example.test'] };
    getUsersNewestFirstMock.mockResolvedValue({ users: [first, second] });
    const pending = Promise.withResolvers<{ metadata: { disabledAt: string } }>();
    getUserMetadataMock.mockReturnValueOnce(pending.promise).mockImplementationOnce(() => {
      queueMicrotask(() => pending.resolve({ metadata: { disabledAt: '0' } }));
      return { metadata: { disabledAt: 0, lastSignInAt: 1 } };
    });

    await renderPage();

    expect(accountState).toHaveBeenCalledTimes(2);
    expect(accountState).toHaveBeenNthCalledWith(1, 'page', { disabledAt: 0 }, false);
    expect(accountState).toHaveBeenNthCalledWith(2, 'page', { disabledAt: '0' }, false);
    const active = within(screen.getByRole('row', { name: /first@example.test/ }));
    const disabled = within(screen.getByRole('row', { name: /second@example.test/ }));
    expect(active.queryByText('Disabled')).not.toBeInTheDocument();
    expect(disabled.getByText('Disabled')).toBeInTheDocument();
  });

  it('retains the last sign-in when reading the directory status fails', async () => {
    getUsersNewestFirstMock.mockResolvedValue({ users: [user([])] });
    getUserMetadataMock.mockResolvedValue({
      metadata: {
        lastSignInAt: 1_725_000_000_000,
        get disabledAt(): number {
          throw new Error('unavailable');
        },
      },
    });

    await renderPage();

    expect(screen.getByTitle('Last sign-in')).toBeInTheDocument();
    expect(screen.queryByText('Disabled')).not.toBeInTheDocument();
  });

  it('escapes only link values while leaving the search field and lookup intact', async () => {
    const search = 'x ~~*+&🦉\uD800y';
    getUsersNewestFirstMock.mockResolvedValue({ users: [], nextPaginationToken: 'next \uDFFF+' });
    await renderPage({ search, type: 'business', cursor: 'old&+' });
    expect(getUsersNewestFirstMock).toHaveBeenCalledWith(
      expect.objectContaining({
        paginationToken: 'old&+',
        query: { email: search },
        includeRecipeIds: ['emailpassword'],
      })
    );
    expect(screen.getByRole('searchbox')).toHaveValue(search);
    const base = '/users?search=x+%7E%7E*%2B%26%F0%9F%A6%89%EF%BF%BDy';
    expect(screen.getByRole('link', { name: 'All' })).toHaveAttribute('href', base);
    expect(screen.getByRole('link', { name: 'Mobile app users' })).toHaveAttribute(
      'href',
      base + '&type=mobile'
    );
    expect(screen.getByRole('link', { name: 'Next →' })).toHaveAttribute(
      'href',
      base + '&cursor=next+%EF%BF%BD%2B&type=business'
    );
    expect(screen.getByRole('link', { name: '← First page' })).toHaveAttribute(
      'href',
      base + '&type=business'
    );
  });

  it('drops the cursor when switching categories and omits unavailable actions', async () => {
    getUsersNewestFirstMock.mockResolvedValue({ users: [], nextPaginationToken: '' });
    await renderPage({ cursor: 'previous', type: 'mobile' });
    expect(screen.getByRole('link', { name: 'Business users' })).toHaveAttribute(
      'href',
      '/users?type=business'
    );
    expect(screen.getByRole('link', { name: 'All' })).toHaveAttribute('href', '/users');
    expect(screen.getByRole('link', { name: '← First page' })).toHaveAttribute(
      'href',
      '/users?type=mobile'
    );
    expect(screen.queryByRole('link', { name: 'Next →' })).not.toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Clear' })).not.toBeInTheDocument();
  });

  it('normalizes repeated query parameters before requesting users', async () => {
    getUsersNewestFirstMock.mockResolvedValue({ users: [], nextPaginationToken: undefined });

    await renderPage({
      search: ['first', 'second'],
      cursor: ['one', 'two'],
      type: ['business', 'mobile'],
    });

    expect(getUsersNewestFirstMock).toHaveBeenCalledWith(
      expect.objectContaining({
        paginationToken: undefined,
        includeRecipeIds: undefined,
        query: undefined,
      })
    );
    expect(screen.queryByRole('link', { name: '← First page' })).not.toBeInTheDocument();
  });

  it('checks each listed account before offering deletion', async () => {
    const listed = user(['emailpassword']);
    getUsersNewestFirstMock.mockResolvedValue({ users: [listed], nextPaginationToken: undefined });

    await renderPage();

    expect(canOfferUserDeletion).toHaveBeenCalledWith(listed, 'admin-1');
  });

  it('does not show first-page navigation for an empty cursor', async () => {
    getUsersNewestFirstMock.mockResolvedValue({ users: [], nextPaginationToken: undefined });

    await renderPage({ cursor: '' });

    expect(screen.queryByRole('link', { name: '← First page' })).not.toBeInTheDocument();
  });
});
