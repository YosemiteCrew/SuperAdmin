import { createElement } from 'react';

import { dashboardLoading } from '@/app/lib/native';

export default function DashboardLoading() {
  return dashboardLoading(createElement);
}
