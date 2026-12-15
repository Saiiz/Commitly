import type { Locale } from './locales';
import type { MessageKey } from './messages/en';
import { en } from './messages/en';
import { fr } from './messages/fr';

export type { MessageKey };
export type MessageVars = Readonly<Record<string, string | number>>;
export type Translate = (key: MessageKey, vars?: MessageVars) => string;

export const CATALOGUES: Record<Locale, Record<MessageKey, string>> = { en, fr };

const PLACEHOLDER = /\{(\w+)\}/g;

/** Replaces `{name}` placeholders. Unknown placeholders are left visible on purpose. */
export function interpolate(template: string, vars?: MessageVars): string {
  if (!vars) return template;
  return template.replace(PLACEHOLDER, (match, name: string) => {
    const value = vars[name];
    return value === undefined ? match : String(value);
  });
}

export function placeholdersOf(template: string): string[] {
  return Array.from(template.matchAll(PLACEHOLDER), (match) => match[1] ?? '').sort();
}

export function createTranslator(locale: Locale): Translate {
  const catalogue = CATALOGUES[locale];
  return (key, vars) => interpolate(catalogue[key], vars);
}
