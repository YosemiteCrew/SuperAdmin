import { createElement } from 'react';
import { IoLockClosedOutline } from 'react-icons/io5';

import { forbiddenPage } from '@/app/lib/native';

import SignOutButton from './SignOutButton';

export default function ForbiddenPage() {
  return forbiddenPage(createElement, IoLockClosedOutline, SignOutButton);
}
