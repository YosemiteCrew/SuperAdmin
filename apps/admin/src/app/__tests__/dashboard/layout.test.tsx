import { render, within } from '@testing-library/react';

import DashboardLayout from '@/app/(routes)/(dashboard)/layout';

const mockSession = jest.fn();
const mockUser = jest.fn();
const mockMetadata = jest.fn();

jest.mock('server-only', () => ({}));
jest.mock('@/app/config/backend', () => ({
  requireSuperAdmin: (kind: string) => mockSession(kind),
}));
jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: { getUser: (id: string) => mockUser(id) },
}));
jest.mock('supertokens-node/recipe/usermetadata', () => ({
  __esModule: true,
  default: { getUserMetadata: (id: string) => mockMetadata(id) },
}));
jest.mock('next/navigation', () => ({
  redirect: (url: string) => {
    throw new Error(`redirect ${url}`);
  },
}));
jest.mock('@/app/ui/layout/Header', () => ({
  Header: (
    props: Readonly<{ email: string; firstName: string | null; lastName: string | null }>
  ) => <header>{[props.email, props.firstName, props.lastName].join('|')}</header>,
}));
jest.mock('@/app/ui/layout/Sidebar', () => ({ Sidebar: () => <nav>Directory</nav> }));
jest.mock('@/app/ui/overlays/CommandPalette', () => ({
  CommandPalette: () => <button type="button">Find</button>,
}));

beforeEach(() => {
  jest.clearAllMocks();
  mockSession.mockResolvedValue({ userId: 'second' });
  mockUser.mockImplementation(async (id: string) => ({ emails: [`${id}@example.invalid`] }));
  mockMetadata.mockResolvedValue({ metadata: {} });
});

it('keeps the active profile and page content separate for simultaneous dashboards', async () => {
  mockSession.mockResolvedValueOnce({ userId: 'first' });
  mockMetadata.mockImplementation(async (id: string) => {
    if (id === 'second') throw new Error('unavailable');
    return { metadata: { firstName: '  Ada ', lastName: ' Blue ' } };
  });
  const panels = await Promise.all([
    DashboardLayout({ children: 'History' }),
    DashboardLayout({ children: 'Directory details' }),
  ]);

  for (const [i, panel] of panels.entries()) {
    const view = within(render(panel).container);
    expect(view.getByRole('navigation')).toHaveTextContent('Directory');
    expect(view.getByRole('button', { name: 'Find' })).toBeInTheDocument();
    expect(view.getByRole('banner').textContent).toBe(
      i === 0 ? 'first@example.invalid|Ada|Blue' : 'second@example.invalid||'
    );
    const main = view.getByRole('main');
    expect(main).toHaveAttribute('id', 'main-content');
    expect(main).toHaveAttribute('tabindex', '-1');
    expect(main.textContent).toBe(i === 0 ? 'History' : 'Directory details');
  }
  expect(mockSession).toHaveBeenCalledTimes(2);
  expect(mockSession).toHaveBeenCalledWith('page');
});

it('returns immediately when the page cannot be opened', async () => {
  const refusal = new Error('unavailable');
  mockSession.mockRejectedValueOnce(refusal);
  await expect(DashboardLayout({ children: null })).rejects.toBe(refusal);
  expect(mockUser).not.toHaveBeenCalled();
  expect(mockMetadata).not.toHaveBeenCalled();
});

it('redirects a missing profile before requesting its details', async () => {
  mockUser.mockResolvedValueOnce(undefined);
  await expect(DashboardLayout({ children: null })).rejects.toThrow(/^redirect \/auth$/);
  expect(mockMetadata).not.toHaveBeenCalled();
});
