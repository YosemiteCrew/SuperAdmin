import { createElement } from 'react';
import { auditViewIntegrity, auditViewReasons } from '@/app/lib/native';
import type { AuditChainStatus } from './types';

const [reasons, missing] = auditViewReasons();
const descriptions = new Map(reasons);

export function AuditIntegrityBanner({ status }: Readonly<{ status: AuditChainStatus }>) {
  return auditViewIntegrity(
    (fact) => {
      switch (fact) {
        case 'read-failed':
        case 'invalid-record':
          return status.reason === fact;
        case 'empty':
          return status.total === 0;
        case 'ok':
          return Boolean(status.ok);
        case 'partial':
          return status.length < status.total;
        case 'located':
          return Boolean(status.brokenAtId);
      }
    },
    createElement,
    {
      get entry() {
        return `${status.brokenAtId}`;
      },
      get reason() {
        return (status.reason && descriptions.get(status.reason)) ?? missing;
      },
      get length() {
        return `${status.length}`;
      },
      get total() {
        return `${status.total}`;
      },
      get older() {
        return status.total - status.length;
      },
      get singular() {
        return status.total === 1;
      },
    },
    (...parts) => parts.join('')
  );
}
