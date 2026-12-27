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
});
