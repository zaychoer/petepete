import * as Sentry from '@sentry/browser';

const EMAIL_RE = /[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}/gi;
const ID_PHONE_RE = /(?:\+?62|0)8[0-9.-]{7,13}/g;
const PUBLIC_TOKEN_URL_RE = /(\/(?:share|rsvp|bill)\/)[^/?#]+/gi;

export function scrubPii(text: string): string {
  return text
    .replace(EMAIL_RE, '[REDACTED_EMAIL]')
    .replace(ID_PHONE_RE, '[REDACTED_PHONE]')
    .replace(PUBLIC_TOKEN_URL_RE, '$1[REDACTED_TOKEN]');
}

export function initSentry(): void {
  const dsn = import.meta.env.VITE_SENTRY_DSN as string | undefined;
  if (!dsn) return;

  Sentry.init({
    dsn,
    environment: (import.meta.env.VITE_SENTRY_ENVIRONMENT as string | undefined) ?? 'development',
    sendDefaultPii: false,
    beforeSend(event) {
      if (event.user) {
        delete event.user.email;
        delete event.user.ip_address;
        delete event.user.username;
      }
      if (event.request?.url) {
        event.request.url = scrubPii(event.request.url);
      }
      if (event.request?.headers) {
        delete event.request.headers.Cookie;
        delete event.request.headers.cookie;
        delete event.request.headers.Authorization;
      }
      if (event.message) {
        event.message = scrubPii(event.message);
      }
      if (event.exception?.values) {
        for (const val of event.exception.values) {
          if (val.value) val.value = scrubPii(val.value);
        }
      }
      return event;
    },
  });

  Sentry.setTag('layer', 'WEB');
}
