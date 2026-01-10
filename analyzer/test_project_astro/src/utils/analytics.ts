// Analytics module

import { formatDate } from './helpers';

export function initAnalytics() {
  console.log('Analytics initialized at', formatDate(new Date()));
}

export function trackEvent(name: string, data?: Record<string, unknown>) {
  console.log('Event:', name, data);
}
