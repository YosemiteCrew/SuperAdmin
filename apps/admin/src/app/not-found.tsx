import type { Metadata } from 'next';

import { NotFoundMessage } from '@/app/ui/NotFoundMessage';

export const metadata: Metadata = {
  title: 'Page not found',
};

export default function NotFound() {
  return (
    <main id="main-content" tabIndex={-1}>
      <NotFoundMessage />
    </main>
  );
}
