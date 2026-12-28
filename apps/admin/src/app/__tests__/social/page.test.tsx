import { render, screen } from '@testing-library/react';

const NOW = Date.parse('2026-12-26T09:00:00.000Z');
const readInstagramConnectionMock = jest.fn();
const fetchPublishingLimitMock = jest.fn();

jest.mock('@/app/config/backend', () => ({ requireSuperAdmin: jest.fn() }));
jest.mock('@/app/lib/serverTime', () => ({ getServerTimestamp: () => NOW }));
jest.mock('@/app/features/social/config', () => ({
  getInstagramConfig: () => ({}),
  getTikTokConfig: () => null,
  missingInstagramEnv: () => [],
  missingTikTokEnv: () => ['TIKTOK_CLIENT_KEY'],
}));
jest.mock('@/app/features/social/store', () => ({
  readConnection: jest.fn(),
  readInstagramConnection: () => readInstagramConnectionMock(),
  toInstagramSummary: (connection: object) => connection,
  toSummary: (connection: object) => connection,
}));
jest.mock('@/app/features/social/instagram', () => ({
  fetchPublishingLimit: () => fetchPublishingLimitMock(),
}));
jest.mock('@/app/features/social/tiktok', () => ({ fetchCreatorInfo: jest.fn() }));
jest.mock('@/app/(routes)/(dashboard)/social/actions', () => ({
  disconnectTikTokAction: jest.fn(),
  disconnectInstagramAction: jest.fn(),
}));
jest.mock('@/app/features/social/postClient', () => ({ submitPost: jest.fn() }));
jest.mock('@/app/features/social/instagramClient', () => ({
  submitReel: jest.fn(),
  finishReel: jest.fn(),
}));

import SocialPage from '@/app/(routes)/(dashboard)/social/page';

const CONNECTION = {
  userId: '178414',
  username: 'yosemite_crew',
  accessToken: 'token',
  connectedAt: NOW - 1000,
  connectedByEmail: 'admin@example.com',
};

const renderPage = async () => render(await SocialPage({ searchParams: Promise.resolve({}) }));

describe('Social page Instagram state', () => {
  beforeEach(() => {
    jest.clearAllMocks();
    fetchPublishingLimitMock.mockResolvedValue({ used: 1, cap: 50 });
  });

  it('offers posting while the connection is still valid', async () => {
    readInstagramConnectionMock.mockResolvedValue({ ...CONNECTION, expiresAt: NOW + 1 });

    await renderPage();

    expect(screen.getByRole('button', { name: 'Post to Instagram' })).toBeInTheDocument();
    expect(screen.queryByText(/lapsed on/)).not.toBeInTheDocument();
  });

  it('shows a lapsed connection as lapsed and does not ask the network about it', async () => {
    readInstagramConnectionMock.mockResolvedValue({ ...CONNECTION, expiresAt: NOW });

    await renderPage();

    expect(screen.getByText(/lapsed on/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Connect Instagram' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Post to Instagram' })).not.toBeInTheDocument();
    expect(fetchPublishingLimitMock).not.toHaveBeenCalled();
  });

  it('keeps the audit link and orders the two callback notices before the cards', async () => {
    readInstagramConnectionMock.mockResolvedValue(null);
    const { container } = render(
      await SocialPage({
        searchParams: Promise.resolve({
          error: ['access_denied', 'missing_code'],
          connected: ['instagram', 'tiktok'],
        }),
      })
    );
    expect(screen.getByRole('heading', { name: 'Social', level: 1 })).toBeVisible();
    expect(screen.getByRole('link', { name: 'audit log' })).toHaveAttribute('href', '/audit');
    const page = container.firstElementChild!;
    expect(page.children[1]).toBe(screen.getByRole('alert'));
    expect(page.children[1]).toHaveTextContent('The connection was cancelled.');
    expect(page.children[2]).toBe(screen.getByRole('status'));
    expect(page.children[2]).toHaveTextContent('Instagram connected.');
    expect(page.children[3]).toHaveTextContent('TikTok');
    expect(page.children[4]).toHaveTextContent('Instagram');
    expect(fetchPublishingLimitMock).not.toHaveBeenCalled();
  });

  it('renders unknown connection errors as plain text, including inherited names', async () => {
    readInstagramConnectionMock.mockResolvedValue(null);
    for (const error of ['constructor', '__proto__', 'toString', '<b>雪</b>', '\ud800']) {
      const { unmount } = render(await SocialPage({ searchParams: Promise.resolve({ error }) }));
      const notice = screen.getByRole('alert');
      expect(notice.textContent).toBe(`The network returned an error: ${error}`);
      expect(notice.childElementCount).toBe(0);
      expect(screen.queryByRole('status')).toBeNull();
      unmount();
    }
  });
});
