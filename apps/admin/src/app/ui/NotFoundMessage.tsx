import { createElement } from 'react';
import Link from 'next/link';

import { missingPage } from '@/app/lib/native';

export function NotFoundMessage({ standalone = false }: Readonly<{ standalone?: boolean }>) {
  return missingPage(standalone, createElement, Link);
}
