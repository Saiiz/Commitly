import type { Locale } from './i18n/locales';

/** Replaces the home directory prefix with `~` for display. */
export function abbreviateHome(path: string, home: string | null): string {
  if (!home) return path;
  const trimmedHome = home.replace(/[\\/]+$/, '');
  if (trimmedHome === '' || !path.startsWith(trimmedHome)) return path;
  const rest = path.slice(trimmedHome.length);
  if (rest === '') return '~';
  if (rest.startsWith('/') || rest.startsWith('\\')) return `~${rest}`;
  // `/home/al` must not abbreviate `/home/alice`.
  return path;
}

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ['year', 365 * 24 * 3600],
  ['month', 30 * 24 * 3600],
  ['week', 7 * 24 * 3600],
  ['day', 24 * 3600],
  ['hour', 3600],
  ['minute', 60],
];

/** "3 days ago" / "il y a 3 jours". Anything under a minute reads as "now". */
export function formatRelativeTime(timestamp: number, now: number, locale: Locale): string {
  const formatter = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' });
  const seconds = Math.round((timestamp - now) / 1000);
  for (const [unit, size] of UNITS) {
    if (Math.abs(seconds) >= size) return formatter.format(Math.round(seconds / size), unit);
  }
  return formatter.format(0, 'second');
}

/** Joins class names, skipping falsy values. */
export function cn(...classes: (string | false | null | undefined)[]): string {
  return classes.filter(Boolean).join(' ');
}
