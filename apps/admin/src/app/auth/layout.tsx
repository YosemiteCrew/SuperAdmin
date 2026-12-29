import { createElement } from 'react';
import type { Metadata } from 'next';
import Image from 'next/image';
import Link from 'next/link';

import { guestLayout } from '@/app/lib/native';

export const metadata: Metadata = {
  title: 'Sign in',
};

export default function AuthLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return guestLayout(createElement, Link, Image, (props) => <main {...props}>{children}</main>);
}
