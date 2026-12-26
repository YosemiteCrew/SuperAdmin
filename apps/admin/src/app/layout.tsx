import type { Metadata } from 'next';
import { Newsreader } from 'next/font/google';
import { headers } from 'next/headers';

import './globals.css';
import { SuperTokensProvider } from './components/supertokensProvider';
import { APP_NAME } from './constants';
import { documentView } from './lib/native';
import { SkipLink } from './ui/layout/SkipLink';

// Serif display face for page titles in the warm-bone language. Self-hosted by
// next/font at build time, so it needs no external font origin in the CSP.
const newsreader = Newsreader({
  subsets: ['latin'],
  weight: ['400', '500'],
  style: ['normal', 'italic'],
  display: 'swap',
  variable: '--font-newsreader',
});

// Runs before paint to set the theme from the saved preference (or the system
// setting), preventing a flash of the wrong theme. Kept tiny and dependency-free.
const NO_FLASH_THEME_SCRIPT = `(function(){try{var t=localStorage.getItem('theme');var m=window.matchMedia('(prefers-color-scheme: dark)').matches;var dark=t==='dark'||((t==='system'||!t)&&m);document.documentElement.setAttribute('data-theme',dark?'dark':'light');}catch(e){}})();`;

const { titlePrefix, description, icons, lang, suppressHydrationWarning, body } = documentView();

export const metadata: Metadata = {
  title: {
    template: titlePrefix + APP_NAME,
    default: APP_NAME,
  },
  description,
  icons,
};

export default async function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  // Per-request nonce set by middleware; lets the inline theme script satisfy
  // the strict (Report-Only) CSP without 'unsafe-inline'.
  const nonce = (await headers()).get('x-nonce') ?? undefined;
  const slots = {
    skip: <SkipLink />,
    provider: <SuperTokensProvider>{children}</SuperTokensProvider>,
  };
  return (
    <html
      lang={lang}
      className={newsreader.variable}
      suppressHydrationWarning={suppressHydrationWarning}
    >
      <head>
        <script nonce={nonce} dangerouslySetInnerHTML={{ __html: NO_FLASH_THEME_SCRIPT }} />
      </head>
      <body suppressHydrationWarning={suppressHydrationWarning}>
        {slots[body[0]]}
        {slots[body[1]]}
      </body>
    </html>
  );
}
