import { render, screen } from '@testing-library/react';
import { Children, isValidElement } from 'react';

import { signOutEverywhereAction } from '@/app/(routes)/(dashboard)/settings/actions';
import SettingsPage from '@/app/(routes)/(dashboard)/settings/page';
import { adminHolderIds, settingsSessionIndices } from '@/app/lib/native';

jest.mock('server-only', () => ({}));
jest.mock('@/app/lib/native', () => {
  const api = jest.requireActual('@/app/lib/native');
  return {
    ...api,
    adminHolderIds: jest.fn(api.adminHolderIds),
    settingsSessionIndices: jest.fn(api.settingsSessionIndices),
  };
});

const authorize = jest.fn();
const user = jest.fn();
const names = jest.fn();
const handles = jest.fn();
const details = jest.fn();
const holders = jest.fn();
const devices = jest.fn();
const activity = jest.fn();
const profile = jest.fn();
const email = jest.fn();
const sessions = jest.fn();
const timeline = jest.fn();
const bootstrap: string[] = [];

jest.mock('@/app/config/backend', () => ({ requireSuperAdmin: (kind: string) => authorize(kind) }));
jest.mock('@/app/config/env.server', () => ({
  serverEnv: {
    supertokensConnectionUri: 'https://core.example.test',
    get superadminBootstrapEmails() {
      return bootstrap;
    },
  },
}));
jest.mock('supertokens-node', () => ({ getUser: (id: string) => user(id) }));
jest.mock('supertokens-node/recipe/usermetadata', () => ({
  getUserMetadata: (id: string) => names(id),
}));
jest.mock('supertokens-node/recipe/session', () => ({
  getAllSessionHandlesForUser: (id: string) => handles(id),
  getSessionInformation: (id: string) => details(id),
}));
jest.mock('supertokens-node/recipe/userroles', () => ({
  getUsersThatHaveRole: (...args: string[]) => holders(...args),
}));
jest.mock('supertokens-node/recipe/totp', () => ({ listDevices: (id: string) => devices(id) }));
jest.mock('@/app/features/audit/store', () => ({
  getAuditEventsForActor: (id: string) => activity(id),
}));
jest.mock('@/app/features/audit/AuditTimeline', () => ({
  AuditTimeline: (props: unknown) => timeline(props),
}));
jest.mock('@/app/ui/components/ThemeToggle', () => ({ ThemeToggle: () => null }));
jest.mock('@/app/(routes)/(dashboard)/settings/actions', () => ({
  signOutEverywhereAction: jest.fn(),
}));
jest.mock('@/app/(routes)/(dashboard)/settings/ProfileForm', () => ({
  ProfileForm: (props: unknown) => profile(props),
}));
jest.mock('@/app/(routes)/(dashboard)/settings/ChangeEmailForm', () => ({
  ChangeEmailForm: (props: unknown) => email(props),
}));
jest.mock('@/app/(routes)/(dashboard)/users/[id]/SessionsSection', () => ({
  SessionsSection: (props: unknown) => sessions(props),
}));

beforeEach(() => {
  jest.clearAllMocks();
  bootstrap.length = 0;
  authorize.mockResolvedValue({ userId: 'owner' });
  user.mockResolvedValue({ emails: ['first@example.test', 'other@example.test'] });
  names.mockResolvedValue({ metadata: { firstName: 'A', lastName: 'B' } });
  handles.mockResolvedValue([]);
  devices.mockResolvedValue({ devices: [] });
  holders.mockResolvedValue({ status: 'OK', users: ['owner'] });
  activity.mockResolvedValue([]);
});

it('stops all data reads when page access is denied', async () => {
  const denied = new Error('Access denied');
  authorize.mockRejectedValueOnce(denied);
  await expect(SettingsPage()).rejects.toBe(denied);
  expect(authorize).toHaveBeenCalledWith('page');
  for (const read of [user, names, handles, holders, devices, activity]) {
    expect(read).not.toHaveBeenCalled();
  }
});

it('uses the directory role result and preserves account and activity ownership', async () => {
  const role = { status: 'OK', users: ['owner'] };
  holders.mockResolvedValueOnce(role);
  const event = { id: 'own-change' };
  activity.mockResolvedValueOnce([event]);
  devices.mockResolvedValueOnce({ devices: [{ verified: false }, { verified: true }] });
  render(await SettingsPage());
  for (const read of [user, names, handles, devices, activity])
    expect(read).toHaveBeenCalledWith('owner');
  expect(holders).toHaveBeenCalledWith('public', 'superadmin');
  expect(adminHolderIds).toHaveBeenCalledWith(role);
  expect(screen.getByText('1 account holds the superadmin role.')).toBeVisible();
  expect(screen.getByText(/^1 verified device ·/)).toBeVisible();
  expect(profile).toHaveBeenCalledWith({ firstName: 'A', lastName: 'B' });
  expect(email).toHaveBeenCalledWith({ currentEmail: 'first@example.test' });
  expect(timeline).toHaveBeenCalledWith(
    expect.objectContaining({ events: [event], showTarget: true })
  );
  expect(screen.getByRole('link', { name: 'Manage' })).toHaveAttribute('href', '/users');
  expect(screen.getByText(/^None configured/)).toBeVisible();
});

it('counts all holders and lists only surviving sessions in their original order', async () => {
  holders.mockResolvedValueOnce({ status: 'OK', users: ['one', 'two'] });
  bootstrap.push('one@example.test', 'two@example.test');
  handles.mockResolvedValueOnce(['one', 'gone', 'two']);
  details
    .mockResolvedValueOnce({ id: 'one' })
    .mockRejectedValueOnce(new Error('gone'))
    .mockResolvedValueOnce({ id: 'two' });
  render(await SettingsPage());
  expect(screen.getByText('2 accounts hold the superadmin role.')).toBeVisible();
  expect(settingsSessionIndices).toHaveBeenCalledWith([true, false, true]);
  expect(screen.getByText('one@example.test, two@example.test')).toBeVisible();
  expect(sessions).toHaveBeenCalledWith({
    sessions: [{ id: 'one' }, { id: 'two' }],
    userId: 'owner',
    showRevokeAll: false,
  });
});

it('keeps session results separate when two settings reads finish in reverse order', async () => {
  const first = Promise.withResolvers<{ id: string }>();
  const started = Promise.withResolvers<void>();
  handles.mockResolvedValueOnce(['slow']).mockResolvedValueOnce(['fast']);
  details
    .mockImplementationOnce(() => {
      started.resolve();
      return first.promise;
    })
    .mockResolvedValueOnce({ id: 'fast' });
  const pending = SettingsPage();
  await started.promise;
  render(await SettingsPage());
  expect(sessions).toHaveBeenLastCalledWith(
    expect.objectContaining({ sessions: [{ id: 'fast' }] })
  );
  first.resolve({ id: 'slow' });
  render(await pending);
  expect(sessions).toHaveBeenLastCalledWith(
    expect.objectContaining({ sessions: [{ id: 'slow' }] })
  );
  expect(settingsSessionIndices).toHaveBeenCalledTimes(2);
});

it('ignores a non-success role list and non-text names without reading its users', async () => {
  const users = jest.fn(() => ['unrelated']);
  holders.mockResolvedValueOnce({
    status: 'UNKNOWN_ROLE_ERROR',
    get users() {
      return users();
    },
  });
  names.mockResolvedValueOnce({ metadata: { firstName: 1, lastName: null } });
  user.mockResolvedValueOnce(undefined);
  render(await SettingsPage());
  expect(users).not.toHaveBeenCalled();
  expect(screen.getByText('0 accounts hold the superadmin role.')).toBeVisible();
  expect(screen.getByText(/^No verified device ·/)).toBeVisible();
  expect(profile).toHaveBeenCalledWith({ firstName: '', lastName: '' });
  expect(email).toHaveBeenCalledWith({ currentEmail: '' });
});

it('keeps the access section available if a role result omits the count', async () => {
  holders.mockResolvedValueOnce({ status: 'OK', users: {} });
  render(await SettingsPage());
  expect(screen.getByText('accounts hold the superadmin role.')).toBeVisible();
  expect(screen.getByRole('link', { name: 'Manage' })).toBeVisible();
});

it('retains the page when optional account details are unavailable', async () => {
  for (const read of [names, handles, holders, devices]) {
    read.mockRejectedValueOnce(new Error('Unavailable'));
  }
  render(await SettingsPage());
  expect(screen.getByText('0 accounts hold the superadmin role.')).toBeVisible();
  expect(screen.getByText(/^Status unavailable ·/)).toBeVisible();
  expect(sessions).toHaveBeenCalledWith(expect.objectContaining({ sessions: [] }));
  expect(profile).toHaveBeenCalledWith({ firstName: '', lastName: '' });
});

it('propagates a failed activity read instead of presenting it as empty history', async () => {
  const error = new Error('History failed');
  activity.mockRejectedValueOnce(error);
  await expect(SettingsPage()).rejects.toBe(error);
});

it('pairs each settings heading with its forms and destinations', async () => {
  profile.mockReturnValueOnce(<span>Profile editor</span>);
  email.mockReturnValueOnce(<span>Email editor</span>);
  timeline.mockReturnValueOnce(<span>Activity list</span>);
  sessions.mockReturnValueOnce(<span>Session list</span>);
  render(await SettingsPage());
  expect(screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent)).toEqual([
    'Profile',
    'Appearance',
    'Security',
    'System',
    'Access',
    'Your recent activity',
  ]);
  const account = screen.getByRole('region', { name: 'Profile' });
  const description = screen.getByRole('heading', { name: 'Appearance' }).parentElement;
  expect(description).toHaveClass('flex-1', 'max-w-max');
  expect(description?.parentElement).toHaveClass('flex-wrap');
  expect(account).toContainElement(screen.getByText('Profile editor'));
  expect(account).toContainElement(screen.getByText('Email editor'));
  expect(account).toHaveTextContent('Signed in as first@example.test');
  const security = screen.getByRole('region', { name: 'Security' });
  expect(security).toContainElement(screen.getByRole('link', { name: 'Manage device' }));
  expect(screen.getByRole('link', { name: 'Manage device' })).toHaveAttribute(
    'href',
    '/auth/mfa/totp'
  );
  const signOut = screen.getByRole('button', { name: 'Sign out everywhere' });
  expect(signOut).toHaveAttribute('type', 'submit');
  expect(security).toContainElement(signOut.closest('form'));
  expect(screen.getByText('Session list')).toBeVisible();
  expect(screen.getByRole('region', { name: 'Access' })).toContainElement(
    screen.getByRole('link', { name: 'Manage' })
  );
  expect(screen.getByText('Activity list').closest('section')).toContainElement(
    screen.getByRole('link', { name: /View all/ })
  );
  expect(screen.getByRole('link', { name: /View all/ })).toHaveAttribute('href', '/audit');
});

it('keeps the session action attached to its own form without calling it during rendering', async () => {
  const forms: unknown[] = [];
  const collect = (node: React.ReactNode) => {
    if (!isValidElement<{ action?: unknown; children?: React.ReactNode }>(node)) return;
    if (node.type === 'form') forms.push(node.props.action);
    Children.forEach(node.props.children, collect);
  };
  collect(await SettingsPage());
  expect(forms).toEqual([signOutEverywhereAction]);
  expect(signOutEverywhereAction).not.toHaveBeenCalled();
});
