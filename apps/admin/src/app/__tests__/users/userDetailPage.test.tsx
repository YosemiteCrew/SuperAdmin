import { render, screen } from '@testing-library/react';
import { accountState, settingsSessionIndices } from '@/app/lib/native';

jest.mock('@/app/lib/native', () => {
  const native = jest.requireActual<typeof import('@/app/lib/native')>('@/app/lib/native');
  return {
    ...native,
    accountState: jest.fn(native.accountState),
    settingsSessionIndices: jest.fn(native.settingsSessionIndices),
  };
});

const getUserMock = jest.fn();
jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: { getUser: (...a: unknown[]) => getUserMock(...a) },
}));

const getAllSessionHandlesMock = jest.fn();
const getSessionInformationMock = jest.fn();
jest.mock('supertokens-node/recipe/session', () => ({
  __esModule: true,
  default: {
    getAllSessionHandlesForUser: (...a: unknown[]) => getAllSessionHandlesMock(...a),
    getSessionInformation: (...a: unknown[]) => getSessionInformationMock(...a),
  },
}));

const getUserMetadataMock = jest.fn();
jest.mock('supertokens-node/recipe/usermetadata', () => ({
  __esModule: true,
  default: { getUserMetadata: (...a: unknown[]) => getUserMetadataMock(...a) },
}));

const listDevicesMock = jest.fn();
jest.mock('supertokens-node/recipe/totp', () => ({
  __esModule: true,
  default: { listDevices: (...a: unknown[]) => listDevicesMock(...a) },
}));

const getRolesForUserMock = jest.fn();
jest.mock('supertokens-node/recipe/userroles', () => ({
  __esModule: true,
  default: { getRolesForUser: (...a: unknown[]) => getRolesForUserMock(...a) },
}));

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: (...a: unknown[]) => requireSuperAdminMock(...a),
}));

jest.mock('@/app/config/env.server', () => ({
  serverEnv: { superadminBootstrapEmails: ['boot@example.com'] },
}));

jest.mock('next/navigation', () => ({
  notFound: jest.fn(() => {
    throw new Error('NEXT_NOT_FOUND');
  }),
}));

const sessionProps = jest.fn();
jest.mock('@/app/(routes)/(dashboard)/users/[id]/SessionsSection', () => ({
  SessionsSection: (props: unknown) => {
    sessionProps(props);
    return <div data-testid="sessions" />;
  },
}));
jest.mock('@/app/(routes)/(dashboard)/users/[id]/ResetMfaButton', () => ({
  ResetMfaButton: () => <div data-testid="reset-mfa" />,
}));
jest.mock('@/app/(routes)/(dashboard)/users/[id]/RoleButton', () => ({
  RoleButton: () => <div data-testid="role-button" />,
}));
jest.mock('@/app/(routes)/(dashboard)/users/DeleteUserButton', () => ({
  DeleteUserButton: () => <div data-testid="delete-user" />,
}));
jest.mock('@/app/(routes)/(dashboard)/users/[id]/DisableUserButton', () => ({
  DisableUserButton: () => <div data-testid="disable-user" />,
}));
jest.mock('@/app/(routes)/(dashboard)/users/[id]/VerifyEmailButton', () => ({
  VerifyEmailButton: () => <div data-testid="verify-email" />,
}));
jest.mock('@/app/(routes)/(dashboard)/users/[id]/ExportAccountDataButton', () => ({
  ExportAccountDataButton: () => <div data-testid="export-account-data" />,
}));
jest.mock('@/app/features/audit/AuditTimeline', () => ({
  AuditTimeline: () => <div data-testid="audit-timeline" />,
}));
jest.mock('@/app/features/audit/store', () => ({
  getAuditEventsForTarget: jest.fn(async () => []),
}));

type AnyUser = Record<string, unknown>;
function makeUser(over: AnyUser = {}): AnyUser {
  return {
    id: 'u-1',
    emails: ['user@example.com'],
    loginMethods: [{ recipeId: 'emailpassword' }],
    tenantIds: ['public'],
    phoneNumbers: [],
    timeJoined: 1_700_000_000_000,
    isPrimaryUser: true,
    ...over,
  };
}

async function renderPage(id = 'u-1') {
  const mod = await import('@/app/(routes)/(dashboard)/users/[id]/page');
  const ui = await mod.default({ params: Promise.resolve({ id }) });
  render(ui);
}

beforeEach(() => {
  jest.clearAllMocks();
  getUserMock.mockResolvedValue(makeUser());
  getAllSessionHandlesMock.mockResolvedValue([]);
  getSessionInformationMock.mockResolvedValue(undefined);
  getUserMetadataMock.mockResolvedValue({ metadata: {} });
  listDevicesMock.mockResolvedValue({ status: 'OK', devices: [] });
  getRolesForUserMock.mockResolvedValue({ roles: [] });
  requireSuperAdminMock.mockResolvedValue({ userId: 'admin-1' });
});

function bootstrapLogin(verified: boolean) {
  return [{ recipeId: 'emailpassword', email: 'boot@example.com', verified }];
}

describe('UserDetailPage', () => {
  it('pairs each account control with its explanation in the original order', async () => {
    getUserMock.mockResolvedValue(
      makeUser({
        loginMethods: [{ recipeId: 'emailpassword', email: 'user@example.com', verified: false }],
        phoneNumbers: ['123', '456'],
        tenantIds: ['first', 'second'],
        isPrimaryUser: false,
      })
    );
    getRolesForUserMock.mockResolvedValue({ roles: ['superadmin'] });
    await renderPage();
    expect(screen.getByRole('link', { name: '← Back to users' })).toHaveAttribute('href', '/users');
    expect(
      screen.getByRole('heading', { level: 1, name: 'user@example.com' }).closest('header')
    ).toContainElement(screen.getByTestId('export-account-data'));
    expect(
      screen.getAllByRole('heading', { level: 2 }).map((element) => element.textContent)
    ).toEqual([
      'Identity',
      'Access',
      'Account status',
      'Email verification',
      'Two-factor authentication',
      'Activity',
      'Danger zone',
    ]);
    expect(screen.getByText('Tenants').nextElementSibling).toHaveTextContent('first, second');
    expect(screen.getByText('Phone numbers').nextElementSibling).toHaveTextContent('123, 456');
    expect(screen.getByText('Primary user').nextElementSibling).toHaveTextContent('No');
    for (const [heading, control] of [
      ['Access', 'role-button'],
      ['Account status', 'disable-user'],
      ['Email verification', 'verify-email'],
      ['Two-factor authentication', 'reset-mfa'],
      ['Activity', 'audit-timeline'],
      ['Danger zone', 'delete-user'],
    ]) {
      expect(screen.getByRole('heading', { name: heading }).closest('section')).toContainElement(
        screen.getByTestId(control)
      );
    }
    expect(screen.getByText('Not verified')).toBeInTheDocument();
    expect(screen.getByTestId('sessions')).toBeInTheDocument();
  });

  it('shows no management or verification controls on a self profile without email methods', async () => {
    requireSuperAdminMock.mockResolvedValue({ userId: 'u-1' });
    await renderPage();
    for (const id of ['verify-email', 'disable-user', 'role-button', 'delete-user']) {
      expect(screen.queryByTestId(id)).toBeNull();
    }
    expect(screen.queryByRole('heading', { name: 'Email verification' })).toBeNull();
    expect(screen.queryByText('Phone numbers')).toBeNull();
    expect(screen.getByText('Primary user').nextElementSibling).toHaveTextContent('Yes');
    expect(screen.getByTestId('sessions')).toBeInTheDocument();
    expect(screen.getByTestId('audit-timeline')).toBeInTheDocument();
  });

  it('distinguishes the first join time from the latest sign-in down to the minute', async () => {
    getUserMock.mockResolvedValue(
      makeUser({ timeJoined: new Date(2023, 11, 31, 23, 58, 42).getTime() })
    );
    getUserMetadataMock.mockResolvedValue({
      metadata: { lastSignInAt: new Date(2024, 0, 1, 0, 9, 12).getTime() },
    });

    await renderPage();
    expect(screen.getByText('First joined').nextElementSibling).toHaveTextContent(
      'Dec 31, 2023, 11:58 PM'
    );
    expect(screen.getByText('Last seen').nextElementSibling).toHaveTextContent(
      'Jan 1, 2024, 12:09 AM'
    );
  });

  it('calls notFound when the user does not exist', async () => {
    getUserMock.mockResolvedValueOnce(undefined);
    await expect(renderPage()).rejects.toThrow('NEXT_NOT_FOUND');
    expect(getAllSessionHandlesMock).not.toHaveBeenCalled();
  });

  it('refuses a denied page before reading either the target or its sessions', async () => {
    const denied = new Error('Access denied');
    requireSuperAdminMock.mockRejectedValueOnce(denied);
    await expect(renderPage()).rejects.toBe(denied);
    expect(getUserMock).not.toHaveBeenCalled();
    expect(getAllSessionHandlesMock).not.toHaveBeenCalled();
    expect(settingsSessionIndices).not.toHaveBeenCalled();
  });

  it('keeps target order and repeats when individual session reads expire or fail', async () => {
    const first = { sessionHandle: 'recent' };
    const last = { sessionHandle: 'older' };
    getAllSessionHandlesMock.mockResolvedValueOnce([
      'recent',
      'expired',
      'gone',
      'recent',
      'older',
    ]);
    getSessionInformationMock
      .mockResolvedValueOnce(first)
      .mockResolvedValueOnce(undefined)
      .mockRejectedValueOnce(new Error('unavailable'))
      .mockResolvedValueOnce(first)
      .mockResolvedValueOnce(last);

    await renderPage('target');
    expect(getAllSessionHandlesMock).toHaveBeenCalledWith('target');
    expect(getSessionInformationMock.mock.calls).toEqual([
      ['recent'],
      ['expired'],
      ['gone'],
      ['recent'],
      ['older'],
    ]);
    expect(settingsSessionIndices).toHaveBeenCalledTimes(1);
    expect(settingsSessionIndices).toHaveBeenCalledWith([true, false, false, true, true]);
    expect(sessionProps).toHaveBeenCalledWith({ sessions: [first, first, last], userId: 'u-1' });
  });

  it('keeps the account visible when session selection fails', async () => {
    getAllSessionHandlesMock.mockResolvedValueOnce(['unavailable']);
    getSessionInformationMock.mockResolvedValueOnce({ sessionHandle: 'unavailable' });
    jest.mocked(settingsSessionIndices).mockImplementationOnce(() => {
      throw new Error('Selection failed');
    });
    await expect(renderPage()).resolves.toBeUndefined();
    expect(screen.getByRole('heading', { name: 'user@example.com' })).toBeVisible();
    expect(sessionProps).toHaveBeenCalledWith({ sessions: [], userId: 'u-1' });
  });

  it('renders a standard (non-admin) user with a role-management button', async () => {
    await renderPage();
    expect(screen.getByRole('heading', { name: 'user@example.com' })).toBeInTheDocument();
    expect(screen.getByText('Standard user')).toBeInTheDocument();
    expect(screen.getByText('Standard account with no super-admin access.')).toBeInTheDocument();
    expect(screen.getByText('No verified TOTP device')).toBeInTheDocument();
    expect(screen.getByText('No sign-in recorded since tracking was enabled')).toBeInTheDocument();
    expect(screen.getByTestId('role-button')).toBeInTheDocument();
    expect(screen.getByTestId('delete-user')).toBeInTheDocument();
  });

  it('renders a role-based super admin with the Role badge and TOTP status', async () => {
    getRolesForUserMock.mockResolvedValue({ roles: ['superadmin'] });
    getUserMetadataMock.mockResolvedValue({ metadata: { lastSignInAt: 1_700_500_000_000 } });
    listDevicesMock.mockResolvedValue({
      status: 'OK',
      devices: [{ name: 'd1', verified: true }],
    });
    getAllSessionHandlesMock.mockResolvedValue(['h1', 'h2']);
    getSessionInformationMock.mockImplementation((h: string) =>
      h === 'h1' ? Promise.resolve({ sessionHandle: 'h1' }) : Promise.reject(new Error('gone'))
    );

    await renderPage();
    expect(screen.getByText('Super admin')).toBeInTheDocument();
    expect(screen.getByText('Role')).toBeInTheDocument();
    expect(screen.getByText('TOTP active (1 device)')).toBeInTheDocument();
    expect(
      screen.getByText('Can manage every user and organization in this panel.')
    ).toBeInTheDocument();
    expect(screen.getByTestId('role-button')).toBeInTheDocument();
  });

  it('marks a bootstrap-allowlisted user as Bootstrap and hides the role button', async () => {
    getUserMock.mockResolvedValue(
      makeUser({ emails: ['boot@example.com'], loginMethods: bootstrapLogin(true) })
    );
    listDevicesMock.mockResolvedValue({
      status: 'OK',
      devices: [
        { name: 'd1', verified: true },
        { name: 'd2', verified: true },
      ],
    });

    await renderPage();
    expect(screen.getByText('Super admin')).toBeInTheDocument();
    expect(screen.getByText('Bootstrap')).toBeInTheDocument();
    expect(screen.getByText('TOTP active (2 devices)')).toBeInTheDocument();
    expect(
      screen.getByText(
        'Granted via the environment bootstrap allowlist and cannot be changed from here.'
      )
    ).toBeInTheDocument();
    expect(screen.queryByTestId('role-button')).not.toBeInTheDocument();
    expect(screen.queryByTestId('disable-user')).not.toBeInTheDocument();
    expect(screen.queryByTestId('delete-user')).not.toBeInTheDocument();
  });

  it('manages an unconfirmed account on a bootstrap email like any other user', async () => {
    getUserMock.mockResolvedValue(
      makeUser({ emails: ['boot@example.com'], loginMethods: bootstrapLogin(false) })
    );

    await renderPage();
    expect(screen.getByText('Standard user')).toBeInTheDocument();
    expect(screen.queryByText('Bootstrap')).not.toBeInTheDocument();
    expect(screen.getByTestId('role-button')).toBeInTheDocument();
    expect(screen.getByTestId('disable-user')).toBeInTheDocument();
    expect(screen.getByTestId('delete-user')).toBeInTheDocument();
  });

  it('blocks self-management when the caller views their own account', async () => {
    requireSuperAdminMock.mockResolvedValue({ userId: 'u-1' });
    await renderPage();
    expect(screen.getByText('You cannot change your own access.')).toBeInTheDocument();
    expect(screen.queryByTestId('role-button')).not.toBeInTheDocument();
    expect(screen.queryByTestId('delete-user')).not.toBeInTheDocument();
  });

  it('shows a disabled account consistently in the heading and status section', async () => {
    getUserMock.mockResolvedValue(makeUser({ emails: ['ana.smith@example.test'] }));
    getUserMetadataMock.mockResolvedValue({ metadata: { disabledAt: 0 } });

    await renderPage();

    expect(screen.getByText('AS')).toBeInTheDocument();
    expect(screen.getAllByText('Disabled')).toHaveLength(2);
    expect(screen.getByText(/blocked from signing in until re-enabled/)).toBeInTheDocument();
    expect(screen.queryByText('Active')).not.toBeInTheDocument();
  });

  it('keeps the detail page active for a text timestamp', async () => {
    getUserMetadataMock.mockResolvedValue({ metadata: { disabledAt: '0', lastSignInAt: 1 } });

    await renderPage();

    expect(accountState).toHaveBeenCalledTimes(1);
    expect(accountState).toHaveBeenCalledWith('page', { disabledAt: '0' }, false);
    expect(screen.getByText('Active')).toBeInTheDocument();
    expect(screen.queryByText('Disabled')).not.toBeInTheDocument();
  });

  it('discards incomplete detail metadata if the timestamp becomes unavailable', async () => {
    const read = jest
      .fn()
      .mockReturnValueOnce(0)
      .mockImplementationOnce(() => {
        throw new Error('unavailable');
      });
    getUserMetadataMock.mockResolvedValue({
      metadata: {
        lastSignInAt: 1_725_000_000_000,
        get disabledAt() {
          return read();
        },
      },
    });

    await renderPage();

    expect(screen.getByText('Active')).toBeInTheDocument();
    expect(screen.getByText(/No sign-in recorded/)).toBeInTheDocument();
    expect(screen.queryByText('Disabled')).not.toBeInTheDocument();
  });

  it('keeps the fallback avatar when the email has no local part', async () => {
    getUserMock.mockResolvedValue(makeUser({ emails: ['@example.test'] }));

    await renderPage();

    expect(screen.getByRole('heading', { name: '@example.test' })).toBeInTheDocument();
    expect(screen.getByText('—', { selector: 'span[aria-hidden]' })).toBeInTheDocument();
  });

  it('still renders when every data loader fails (catch paths)', async () => {
    getAllSessionHandlesMock.mockRejectedValue(new Error('x'));
    getUserMetadataMock.mockRejectedValue(new Error('x'));
    listDevicesMock.mockRejectedValue(new Error('x'));
    getRolesForUserMock.mockRejectedValue(new Error('x'));
    await renderPage();
    expect(screen.getByText('Standard user')).toBeInTheDocument();
    expect(screen.getByTestId('sessions')).toBeInTheDocument();
  });

  it('falls back gracefully for a user with no emails, methods, or phone, and shows phone when present', async () => {
    getUserMock.mockResolvedValue(
      makeUser({
        emails: [],
        loginMethods: [],
        tenantIds: [],
        phoneNumbers: ['+15551230000'],
        isPrimaryUser: false,
      })
    );
    await renderPage();
    expect(screen.getByText('+15551230000')).toBeInTheDocument();
    expect(screen.getByText('No')).toBeInTheDocument();
  });
});

describe('generateMetadata', () => {
  it('does not read a private user record before authorization', async () => {
    requireSuperAdminMock.mockRejectedValueOnce(new Error('NEXT_REDIRECT'));
    const mod = await import('@/app/(routes)/(dashboard)/users/[id]/page');
    await expect(mod.generateMetadata({ params: Promise.resolve({ id: 'u-1' }) })).rejects.toThrow(
      'NEXT_REDIRECT'
    );
    expect(getUserMock).not.toHaveBeenCalled();
  });

  it('uses the user email as the title', async () => {
    getUserMock.mockResolvedValueOnce(makeUser({ emails: ['meta@example.com'] }));
    const mod = await import('@/app/(routes)/(dashboard)/users/[id]/page');
    await expect(mod.generateMetadata({ params: Promise.resolve({ id: 'u-1' }) })).resolves.toEqual(
      { title: 'meta@example.com' }
    );
  });

  it('falls back to a default title when the lookup throws', async () => {
    getUserMock.mockRejectedValueOnce(new Error('boom'));
    const mod = await import('@/app/(routes)/(dashboard)/users/[id]/page');
    await expect(mod.generateMetadata({ params: Promise.resolve({ id: 'u-1' }) })).resolves.toEqual(
      { title: 'User detail' }
    );
  });

  it('falls back to a default title when there is no user', async () => {
    getUserMock.mockResolvedValueOnce(undefined);
    const mod = await import('@/app/(routes)/(dashboard)/users/[id]/page');
    await expect(mod.generateMetadata({ params: Promise.resolve({ id: 'u-1' }) })).resolves.toEqual(
      { title: 'User detail' }
    );
  });
});

describe('UserDetailPage login methods', () => {
  /**
   * The Login methods field printed SuperTokens recipe ids, so an operator read
   * `emailpassword, passwordless` on a record they may have to act on. The
   * unknown case matters as much as the known ones: this panel does not
   * enumerate the core's recipes, and rendering nothing would delete a sign-in
   * method from the account's own page.
   */
  it('names every known recipe in words', async () => {
    getUserMock.mockResolvedValue(
      makeUser({
        loginMethods: [
          { recipeId: 'emailpassword' },
          { recipeId: 'thirdparty' },
          { recipeId: 'passwordless' },
        ],
      })
    );

    await renderPage();

    expect(
      screen.getByText('Email and password, Social sign-in, One-time code')
    ).toBeInTheDocument();
    expect(screen.queryByText(/emailpassword/)).not.toBeInTheDocument();
  });

  it('shows each method once in first-seen order on the account', async () => {
    const ids = ['constructor', 'thirdparty', 'emailpassword', 'thirdparty', 'constructor'];
    getUserMock.mockResolvedValue(
      makeUser({ loginMethods: ids.map((recipeId) => ({ recipeId })) })
    );

    await renderPage();

    expect(screen.getByText('constructor, Social sign-in, Email and password')).toBeInTheDocument();
  });

  it('shows a recipe it does not know as its raw id', async () => {
    getUserMock.mockResolvedValue(makeUser({ loginMethods: [{ recipeId: 'webauthn' }] }));

    await renderPage();

    expect(screen.getByText('webauthn')).toBeInTheDocument();
  });
});
