/**
 * @jest-environment node
 */

import { accountState, disableChange, inviteReturnTo, isMfaComplete } from '@/app/lib/native';

test('requires a completed second step with an explicit boolean result', () => {
  for (const value of [
    undefined,
    null,
    true,
    'true',
    {},
    { v: 1 },
    { v: 'true' },
    { v: false },
    Object.assign(() => true, { v: true }),
  ]) {
    expect(isMfaComplete({ 'st-mfa': value })).toBe(false);
  }
  expect(isMfaComplete({ 'st-mfa': { v: true } })).toBe(true);
});

test('keeps only the first invitation value with its original encoding rules', () => {
  expect(inviteReturnTo()).toBeNull();
  expect(inviteReturnTo('/accept-invite?token=a%2Bb+c&token=z&extra=yes')).toBe(
    '/accept-invite?token=a%2Bb%20c'
  );
  expect(inviteReturnTo('accept-invite?token=%E2%9C%93')).toBe('/accept-invite?token=%E2%9C%93');
  for (const candidate of [
    undefined,
    '',
    '/accept-invite?token=&token=x',
    '/accept-invite/',
    'http://[',
    '//example.test/accept-invite?token=x',
  ]) {
    expect(inviteReturnTo(candidate)).toBeNull();
  }
});

test('preserves account status across absent, nonnumeric and existing dates', () => {
  for (const value of [0, -1, 1, Number.NaN, Number.POSITIVE_INFINITY]) {
    expect(accountState('page', { disabledAt: value }, false)).toBe('blocked');
    expect(disableChange({ disabledAt: value, rejectionDisabled: 'true' })).toBe('unchanged');
    expect(disableChange({ disabledAt: value, rejectionDisabled: true })).toBe('manual');
  }
  for (const value of [undefined, null, true, '123']) {
    expect(accountState('mutation', { disabledAt: value }, false)).toBe('active');
    expect(disableChange({ disabledAt: value })).toBe('disable');
  }
  expect(accountState('page', null, false)).toBe('active');
  expect(accountState('mutation', null, false)).toBe('blocked');
  expect(accountState('signin', null, false)).toBe('retry');
  expect(accountState('signin', null, true)).toBe('blocked');
});
