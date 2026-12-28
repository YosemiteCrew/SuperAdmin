import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse } from 'postcss';
import { render, screen } from '@testing-library/react';

jest.mock('@/app/(routes)/(dashboard)/social/actions', () => ({
  disconnectTikTokAction: jest.fn(),
  disconnectInstagramAction: jest.fn(),
}));
jest.mock('@/app/features/social/postClient', () => ({ submitPost: jest.fn() }));
jest.mock('@/app/features/social/instagramClient', () => ({
  submitReel: jest.fn(),
  finishReel: jest.fn(),
}));

import {
  InstagramConnected,
  InstagramDisconnected,
  InstagramLapsed,
  InstagramUnconfigured,
} from '@/app/(routes)/(dashboard)/social/InstagramCard';
import {
  TikTokConnected,
  TikTokDisconnected,
  TikTokUnconfigured,
} from '@/app/(routes)/(dashboard)/social/TikTokCard';
import { formatDate } from '@/app/(routes)/(dashboard)/social/cardStyles';

const NOW = 1_700_000_000_000;

const TIKTOK = {
  openId: 'oid',
  displayName: 'yosemitecrew',
  scope: 'video.publish',
  expiresAt: NOW,
  refreshExpiresAt: NOW,
  connectedAt: NOW,
  connectedByEmail: 'admin@example.com',
};

const INSTAGRAM = {
  userId: '178414',
  username: 'yosemite_crew',
  expiresAt: NOW,
  connectedAt: NOW,
  connectedByEmail: 'admin@example.com',
};

const CREATOR = {
  nickname: 'Yosemite',
  privacyOptions: ['SELF_ONLY' as const],
  maxVideoSeconds: 600,
  commentDisabled: false,
  duetDisabled: false,
  stitchDisabled: false,
};

describe('Keyboard navigation in the composer', () => {
  const css = parse(readFileSync(join(process.cwd(), 'src/app/globals.css'), 'utf8'));
  const padding: string[] = [];
  css.walkRules((rule) => {
    rule.walkDecls('scroll-padding-block', (declaration) => {
      if (declaration.value === '6rem') padding.push(rule.selector);
    });
  });

  it.each([
    ['TikTok', <TikTokConnected key="tiktok" connection={TIKTOK} creator={CREATOR} />],
    ['Instagram', <InstagramConnected key="instagram" connection={INSTAGRAM} limit={null} />],
  ] as const)('reserves room to show the full %s caption when tabbing', (_network, card) => {
    render(<main>{card}</main>);
    const content = screen.getByRole('main');
    expect(content).toContainElement(screen.getByRole('textbox', { name: 'Caption' }));
    expect(padding.some((selector) => content.matches(selector))).toBe(true);
  });

  it('leaves other text areas alone', () => {
    render(
      <main>
        <textarea aria-label="Notes" />
      </main>
    );
    const content = screen.getByRole('main');
    expect(padding.some((selector) => content.matches(selector))).toBe(false);
  });
});

describe('formatDate', () => {
  it('renders a readable date rather than an epoch number', () => {
    expect(formatDate(NOW)).toMatch(/\d{1,2}\s\w+\s\d{4}/);
  });
});

describe('TikTok card', () => {
  it('names the account and who connected it', () => {
    render(<TikTokConnected connection={TIKTOK} creator={CREATOR} />);
    expect(screen.getByText('@yosemitecrew')).toBeInTheDocument();
    expect(screen.getByText(/admin@example.com/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Post to TikTok' })).toBeInTheDocument();
  });

  it('warns and offers only drafts when the posting rules are unavailable', () => {
    render(<TikTokConnected connection={TIKTOK} creator={null} />);
    expect(screen.getByText(/only inbox drafts are offered/)).toBeInTheDocument();
    // With no creator info there is no audience list to choose from.
    expect(screen.queryByLabelText('Audience')).not.toBeInTheDocument();
  });

  it('falls back to a generic label when the handle is unknown', () => {
    render(<TikTokConnected connection={{ ...TIKTOK, displayName: '' }} creator={CREATOR} />);
    expect(screen.getByText(/the TikTok account/)).toBeInTheDocument();
  });

  it('offers a connect button, not a link, when disconnected', () => {
    render(<TikTokDisconnected />);
    expect(screen.getByRole('button', { name: 'Connect TikTok' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Connect TikTok' })).not.toBeInTheDocument();
  });

  it('lists exactly the missing variables when unconfigured', () => {
    render(<TikTokUnconfigured missing={['TIKTOK_CLIENT_KEY', 'SOCIAL_TOKEN_KEY']} />);
    expect(screen.getByText('TIKTOK_CLIENT_KEY')).toBeInTheDocument();
    expect(screen.getByText('SOCIAL_TOKEN_KEY')).toBeInTheDocument();
  });
});

describe('Instagram card', () => {
  it('names the account and shows the publishing quota', () => {
    render(<InstagramConnected connection={INSTAGRAM} limit={{ used: 3, cap: 50 }} />);
    expect(screen.getByText('@yosemite_crew')).toBeInTheDocument();
    expect(screen.getByText(/3 of 50 posts used/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Post to Instagram' })).toBeInTheDocument();
  });

  it('omits the quota line when the limit could not be read', () => {
    render(<InstagramConnected connection={INSTAGRAM} limit={null} />);
    expect(screen.queryByText(/posts used/)).not.toBeInTheDocument();
  });

  it('falls back to a generic label when the handle is unknown', () => {
    render(<InstagramConnected connection={{ ...INSTAGRAM, username: '' }} limit={null} />);
    expect(screen.getByText(/the Instagram account/)).toBeInTheDocument();
  });

  it('offers a connect button, not a link, when disconnected', () => {
    render(<InstagramDisconnected />);
    expect(screen.getByRole('button', { name: 'Connect Instagram' })).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Connect Instagram' })).not.toBeInTheDocument();
  });

  it('says a lapsed connection is over and offers to connect again', () => {
    render(<InstagramLapsed connection={INSTAGRAM} />);
    expect(screen.getByText('@yosemite_crew')).toBeInTheDocument();
    expect(screen.getByText(/lapsed on/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Connect Instagram' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /disconnect/i })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Post to Instagram' })).not.toBeInTheDocument();
  });

  it('names a lapsed connection generically when the handle is unknown', () => {
    render(<InstagramLapsed connection={{ ...INSTAGRAM, username: '' }} />);
    expect(screen.getByText(/the Instagram account/)).toBeInTheDocument();
  });

  it('lists the missing variables and explains which app id is meant', () => {
    render(<InstagramUnconfigured missing={['INSTAGRAM_APP_ID']} />);
    expect(screen.getByText('INSTAGRAM_APP_ID')).toBeInTheDocument();
    expect(screen.getByText(/not the Meta app id/)).toBeInTheDocument();
  });
});
