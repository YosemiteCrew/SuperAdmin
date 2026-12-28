import type { Metadata } from 'next';
import { createElement } from 'react';
import { prisma } from '@superadmin/database';
import { requireSuperAdmin } from '@/app/config/backend';
import { apListing, apOverview } from '@/app/lib/native';
import { InstancesTable, type LicenseTokenRow } from './InstancesTable';

export const metadata: Metadata = {
  title: 'AP Federation',
};

export default async function APFederationPage() {
  await requireSuperAdmin('page');

  // Select the rendered columns only. An unselected `findMany` returns `token`
  // - the complete signed license JWT, stored so it can be re-served - and
  // these rows are handed straight to a client component, so every column here
  // is serialised into the payload the browser receives. The table never shows
  // that field; without the select it shipped anyway, for every token ever
  // issued, on every load.
  //
  // The `LicenseTokenRow` annotation covers ONE of the two ways this regresses,
  // and it is worth knowing which. Widening is caught: add a column to the Pick
  // without adding it here and tsc fails TS2322 on this line. Deleting the
  // select is NOT caught - assignability is structural and excess-property
  // checking applies only to object literals, so the full `APLicenseToken[]` an
  // unselected query returns is assignable to `LicenseTokenRow[]` and compiles
  // clean. Both measured, not reasoned.
  //
  // What catches the deletion is `toHaveProperty('select')` in
  // __tests__/ap/apFederationPage.test.tsx. Do not read that assertion as
  // boilerplate - it is the only thing standing between this query and the
  // defect it was written for.
  const tokens: LicenseTokenRow[] = await prisma.aPLicenseToken.findMany(apListing());
  return apOverview(tokens, Date.now, InstancesTable, createElement);
}
