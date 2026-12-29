import { render, screen, within } from '@testing-library/react';

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  requireSuperAdmin: (...args: unknown[]) => requireSuperAdminMock(...args),
}));
jest.mock('@/app/config', () => ({
  config: {
    api: {
      baseUrls: {
        production: 'https://api.example.com',
        development: 'https://api-dev.example.com',
      },
    },
  },
}));
jest.mock('next/headers', () => ({
  headers: jest.fn().mockResolvedValue({ get: () => 'session=present' }),
}));

const listOrganizationsMock = jest.fn();
jest.mock('@/app/features/organizations/services/organizationsService', () => ({
  listOrganizations: (...args: unknown[]) => listOrganizationsMock(...args),
}));
jest.mock('@/app/(routes)/(dashboard)/organizations/OrganizationAvatar', () => ({
  OrganizationAvatar: () => null,
}));
jest.mock('@/app/(routes)/(dashboard)/organizations/OrganizationRowActions', () => ({
  OrganizationRowActions: () => null,
}));

beforeEach(() => {
  jest.clearAllMocks();
  requireSuperAdminMock.mockResolvedValue({ userId: 'admin-1' });
  listOrganizationsMock.mockResolvedValue([
    {
      id: 'org-1',
      name: 'Acme Vet',
      type: 'HOSPITAL',
      isVerified: true,
      isActive: true,
      memberCount: 1,
      createdAt: '2026-01-01T00:00:00.000Z',
    },
  ]);
});

describe('OrganizationsPage', () => {
  it('shows the local creation date or a dash in the matching row', async () => {
    const { default: Page } = await import('@/app/(routes)/(dashboard)/organizations/page');
    const createdAt = '2026-01-01T00:15:00Z';
    const practice = { type: 'HOSPITAL', isVerified: true, isActive: true, memberCount: 1 };
    listOrganizationsMock.mockResolvedValueOnce([
      { ...practice, id: 'one', name: 'Birch', createdAt },
      { ...practice, id: 'two', name: 'Alder', createdAt: 'invalid' },
    ]);
    render(await Page({ searchParams: Promise.resolve({}) }));

    const day = new Intl.DateTimeFormat('en-US', { dateStyle: 'medium' }).format(
      new Date(createdAt)
    );
    const birch = within(screen.getByRole('row', { name: /Birch/ }));
    const alder = within(screen.getByRole('row', { name: /Alder/ }));
    expect(birch.getByRole('cell', { name: day })).toBeInTheDocument();
    expect(alder.getByRole('cell', { name: '—' })).toBeInTheDocument();
  });

  it('rejects repeated query parameters and loads the safe default view', async () => {
    const mod = await import('@/app/(routes)/(dashboard)/organizations/page');

    render(
      await mod.default({
        searchParams: Promise.resolve({
          status: ['verified', 'suspended'],
          search: ['first', 'second'],
          demo: ['1', '0'],
          env: ['development', 'production'],
        }),
      })
    );

    expect(listOrganizationsMock).toHaveBeenCalledWith({
      headers: { cookie: 'session=present' },
      baseUrl: 'https://api.example.com',
    });
    expect(screen.getByRole('link', { name: /^All 1$/ })).toHaveAttribute('aria-current', 'page');
    expect(screen.getByRole('searchbox', { name: 'Search organizations by name' })).toHaveValue('');
  });

  it('carries the backend and status into search without recounting the filtered rows', async () => {
    const { default: Page } = await import('@/app/(routes)/(dashboard)/organizations/page');
    const business = { type: 'HOSPITAL', isActive: true, memberCount: 0, createdAt: null };
    listOrganizationsMock.mockResolvedValueOnce([
      { ...business, id: 'one', name: 'Birch', isVerified: false },
      { ...business, id: 'two', name: 'Birch East', isVerified: true },
    ]);
    render(
      await Page({
        searchParams: Promise.resolve({ status: 'pending', env: 'development', search: ' Birch ' }),
      })
    );
    const search = screen.getByRole('searchbox', { name: 'Search organizations by name' });
    expect(search.closest('form')).toHaveFormValues({
      env: 'development',
      status: 'pending',
      search: 'Birch',
    });
    expect(screen.getByRole('link', { name: 'Birch' })).toHaveAttribute(
      'href',
      '/organizations/one?env=development'
    );
    expect(screen.queryByText('Birch East')).not.toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'All 2' })).toHaveAttribute(
      'href',
      '/organizations?search=Birch&env=development'
    );
    expect(screen.getByRole('link', { name: 'Pending 1' })).toHaveAttribute('aria-current', 'page');
    expect(screen.getByRole('link', { name: 'Verified 1' })).toBeInTheDocument();
    expect(screen.getByText('1 business is awaiting verification')).toBeInTheDocument();
    expect(screen.getAllByRole('columnheader').map((el) => el.textContent)).toEqual([
      'Name',
      'Type',
      'Status',
      'Members',
      'Created',
      'Actions',
    ]);
  });

  it('offers another backend during a failed read without showing directory controls', async () => {
    const { default: Page } = await import('@/app/(routes)/(dashboard)/organizations/page');
    listOrganizationsMock.mockRejectedValueOnce(new Error('Unavailable'));
    render(
      await Page({
        searchParams: Promise.resolve({
          search: 'two rooms',
          status: 'verified',
          env: 'development',
        }),
      })
    );
    const backends = within(screen.getByRole('navigation', { name: 'Platform backend' }));
    expect(backends.getByRole('link', { name: 'Production' })).toHaveAttribute(
      'href',
      '/organizations?status=verified&search=two+rooms'
    );
    expect(screen.getByText(/Couldn't reach the platform backend/)).toBeInTheDocument();
    expect(screen.queryByRole('searchbox')).not.toBeInTheDocument();
    expect(screen.queryByRole('table')).not.toBeInTheDocument();
    expect(screen.queryByText('No organizations yet.')).not.toBeInTheDocument();
  });

  it('keeps the search field and status totals when there are no matching names', async () => {
    const { default: Page } = await import('@/app/(routes)/(dashboard)/organizations/page');
    render(
      await Page({ searchParams: Promise.resolve({ search: ' Birch ', status: 'verified' }) })
    );
    expect(screen.getByText('No organizations match these filters.')).toBeInTheDocument();
    expect(screen.getByRole('searchbox')).toHaveValue('Birch');
    expect(screen.getByRole('link', { name: 'Verified 1' })).toHaveAttribute(
      'aria-current',
      'page'
    );
    expect(screen.queryByRole('table')).not.toBeInTheDocument();
  });

  it('uses the first identifier for the business link before reading the action and row key', async () => {
    const { default: Page } = await import('@/app/(routes)/(dashboard)/organizations/page');
    const identifiers = ['profile', 'action', 'row'];
    const readId = jest.fn(() => identifiers.shift());
    listOrganizationsMock.mockResolvedValueOnce([
      {
        get id() {
          return readId();
        },
        name: 'Birch',
        type: 'HOSPITAL',
        isVerified: true,
        isActive: true,
        memberCount: 1,
        createdAt: '2026-02-01T12:00:00Z',
      },
    ]);
    render(await Page({ searchParams: Promise.resolve({}) }));
    expect(screen.getByRole('link', { name: 'Birch' })).toHaveAttribute(
      'href',
      '/organizations/profile'
    );
    expect(readId).toHaveBeenCalledTimes(3);
  });
});
