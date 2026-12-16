import { getVersion } from '@tauri-apps/api/app';
import { isTauri } from '@tauri-apps/api/core';
import { Check } from 'lucide-react';
import { useEffect, useId, useState } from 'react';
import type { ReactNode } from 'react';

import { SegmentedControl } from '@/components/ui/SegmentedControl';
import { cn } from '@/lib/format';
import { useI18n } from '@/lib/i18n/I18nProvider';
import { LOCALES, LOCALE_NATIVE_NAMES } from '@/lib/i18n/locales';
import type { Locale } from '@/lib/i18n/locales';

import { DARK_VARIANTS } from './settings';
import type { CommitConvention, DarkVariant } from './settings';
import { useSettings } from './SettingsProvider';

/** Format examples, written in the commit language rather than the interface language. */
const CONVENTION_EXAMPLES: Record<Locale, Record<CommitConvention, string>> = {
  en: {
    conventional: 'feat(auth): add login validation',
    simple: 'Add login validation',
  },
  fr: {
    conventional: 'feat(auth): ajouter la validation de connexion',
    simple: 'Ajouter la validation de connexion',
  },
};

export function SettingsView() {
  const { t } = useI18n();
  const { settings, updateSettings } = useSettings();
  const localeOptions = LOCALES.map((locale) => ({
    value: locale,
    label: LOCALE_NATIVE_NAMES[locale],
  }));

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto w-full max-w-[760px] px-10 py-12">
        <header className="mb-10">
          <h1 className="text-2xl font-semibold tracking-[-0.01em] text-fg">
            {t('settings.title')}
          </h1>
          <p className="mt-1 text-sm text-fg-muted">{t('settings.autosave')}</p>
        </header>

        <SettingsSection title={t('settings.appearance')}>
          <Row label={t('settings.theme')} hint={t('settings.themeHint')}>
            <SegmentedControl
              label={t('settings.theme')}
              value={settings.themeMode}
              onChange={(themeMode) => {
                updateSettings({ themeMode });
              }}
              options={[
                { value: 'system', label: t('settings.theme.system') },
                { value: 'light', label: t('settings.theme.light') },
                { value: 'dark', label: t('settings.theme.dark') },
              ]}
            />
          </Row>
          <Row label={t('settings.darkVariant')} hint={t('settings.darkVariantHint')} stacked>
            <DarkVariantPicker
              value={settings.darkVariant}
              onChange={(darkVariant) => {
                updateSettings({ darkVariant });
              }}
            />
          </Row>
        </SettingsSection>

        <SettingsSection title={t('settings.language')}>
          <Row label={t('settings.interfaceLanguage')}>
            <SegmentedControl
              label={t('settings.interfaceLanguage')}
              value={settings.interfaceLanguage}
              options={localeOptions}
              onChange={(interfaceLanguage) => {
                updateSettings({ interfaceLanguage });
              }}
            />
          </Row>
          <Row label={t('settings.commitLanguage')} hint={t('settings.commitLanguageHint')}>
            <SegmentedControl
              label={t('settings.commitLanguage')}
              value={settings.commitLanguage}
              options={localeOptions}
              onChange={(commitLanguage) => {
                updateSettings({ commitLanguage });
              }}
            />
          </Row>
        </SettingsSection>

        <SettingsSection title={t('settings.commits')} note={t('settings.preferencesNote')}>
          <Row label={t('settings.convention')} hint={t('settings.conventionHint')}>
            <div className="flex flex-col items-end gap-2">
              <SegmentedControl
                label={t('settings.convention')}
                value={settings.commitConvention}
                onChange={(commitConvention) => {
                  updateSettings({ commitConvention });
                }}
                options={[
                  { value: 'conventional', label: t('settings.convention.conventional') },
                  { value: 'simple', label: t('settings.convention.simple') },
                ]}
              />
              <code
                lang={settings.commitLanguage}
                className="selectable rounded-control bg-canvas px-2 py-1 text-xs text-fg-muted"
              >
                {CONVENTION_EXAMPLES[settings.commitLanguage][settings.commitConvention]}
              </code>
            </div>
          </Row>
          <Row label={t('settings.style')} hint={t('settings.styleHint')}>
            <SegmentedControl
              label={t('settings.style')}
              value={settings.commitStyle}
              onChange={(commitStyle) => {
                updateSettings({ commitStyle });
              }}
              options={[
                { value: 'short', label: t('settings.style.short') },
                { value: 'standard', label: t('settings.style.standard') },
                { value: 'detailed', label: t('settings.style.detailed') },
              ]}
            />
          </Row>
        </SettingsSection>

        <SettingsSection title={t('settings.about')}>
          <AboutList />
        </SettingsSection>
      </div>
    </div>
  );
}

function SettingsSection({
  title,
  note,
  children,
}: {
  title: string;
  note?: string;
  children: ReactNode;
}) {
  const headingId = useId();
  return (
    <section
      aria-labelledby={headingId}
      className="border-t border-line py-7 first-of-type:pt-0 first-of-type:border-t-0"
    >
      <h2 id={headingId} className="text-base font-semibold text-fg">
        {title}
      </h2>
      {note ? <p className="mt-1 text-sm text-fg-muted">{note}</p> : null}
      <div className="mt-5 space-y-6">{children}</div>
    </section>
  );
}

function Row({
  label,
  hint,
  stacked = false,
  children,
}: {
  label: string;
  hint?: string;
  stacked?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      className={cn(
        'gap-x-8 gap-y-3',
        stacked ? 'flex flex-col' : 'grid grid-cols-[minmax(0,1fr)_auto] items-start',
      )}
    >
      <div className="min-w-0">
        <p className="text-sm font-medium text-fg">{label}</p>
        {hint ? <p className="mt-0.5 max-w-[46ch] text-sm text-fg-muted">{hint}</p> : null}
      </div>
      {children}
    </div>
  );
}

function DarkVariantPicker({
  value,
  onChange,
}: {
  value: DarkVariant;
  onChange: (value: DarkVariant) => void;
}) {
  const { t } = useI18n();
  const name = useId();
  return (
    <div
      role="radiogroup"
      aria-label={t('settings.darkVariant')}
      className="grid grid-cols-3 gap-3"
    >
      {DARK_VARIANTS.map((variant) => {
        const checked = variant === value;
        return (
          <label key={variant} className="group relative block">
            <input
              type="radio"
              name={name}
              value={variant}
              checked={checked}
              onChange={() => {
                onChange(variant);
              }}
              className="peer sr-only"
            />
            <span
              className={cn(
                'block rounded-panel border p-2 transition-[border-color,box-shadow] duration-150',
                'peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-accent',
                checked
                  ? 'border-accent shadow-[0_0_0_1px_var(--accent)]'
                  : 'border-line group-hover:border-line-strong',
              )}
            >
              <VariantPreview variant={variant} />
              <span className="mt-2.5 flex items-center justify-between gap-2 px-1">
                <span className="text-sm font-medium text-fg">
                  {t(`settings.variant.${variant}`)}
                </span>
                {checked ? <Check aria-hidden="true" className="size-4 text-accent-text" /> : null}
              </span>
              <span className="block px-1 pb-0.5 text-xs text-fg-muted">
                {t(`settings.variant.${variant}Hint`)}
              </span>
            </span>
          </label>
        );
      })}
    </div>
  );
}

/**
 * Miniature workspace rendered with the variant's real tokens: the
 * `data-theme` attribute scopes the CSS variables to this element.
 */
function VariantPreview({ variant }: { variant: DarkVariant }) {
  return (
    <span
      aria-hidden="true"
      data-theme={variant}
      className="flex h-16 overflow-hidden rounded-[7px] border border-line bg-canvas"
    >
      <span className="w-3 border-r border-line bg-surface" />
      <span className="flex flex-1 flex-col gap-1.5 p-2">
        <span className="h-1.5 w-2/3 rounded-full bg-fg/80" />
        <span className="h-1.5 w-1/2 rounded-full bg-fg-faint/60" />
        <span className="mt-auto flex gap-1">
          <span className="h-1.5 w-5 rounded-full bg-added" />
          <span className="h-1.5 w-3 rounded-full bg-deleted" />
        </span>
      </span>
      <span className="flex w-1/3 items-end border-l border-line bg-surface p-2">
        <span className="h-3 w-full rounded-[3px] bg-accent-solid" />
      </span>
    </span>
  );
}

function AboutList() {
  const { t } = useI18n();
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    getVersion()
      .then((value) => {
        if (active) setVersion(value);
      })
      .catch(() => {
        // The version row then shows a dash.
      });
    return () => {
      active = false;
    };
  }, []);

  const rows: [string, ReactNode][] = [
    [t('settings.version'), version ?? '—'],
    [t('settings.engine'), t('settings.engineValue')],
    [t('settings.license'), 'MIT'],
    [t('settings.source'), 'github.com/Saiiz/Commitly'],
  ];

  return (
    <dl className="divide-y divide-line rounded-panel border border-line">
      {rows.map(([term, description]) => (
        <div key={term} className="grid grid-cols-[180px_minmax(0,1fr)] gap-4 px-4 py-3 text-sm">
          <dt className="text-fg-muted">{term}</dt>
          <dd className="selectable text-fg">{description}</dd>
        </div>
      ))}
    </dl>
  );
}
