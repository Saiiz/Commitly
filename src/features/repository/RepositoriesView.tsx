import { X } from 'lucide-react';
import { useState } from 'react';

import { Button } from '@/components/ui/Button';
import { InlineAlert } from '@/components/ui/InlineAlert';
import { Kbd } from '@/components/ui/Kbd';
import { useI18n } from '@/lib/i18n/I18nProvider';
import { abbreviateHome, cn, formatRelativeTime } from '@/lib/format';
import { ariaKeyShortcut, formatShortcut } from '@/lib/platform';

import type { RecentRepository } from './recent';
import type { RepositorySession } from './useRepositorySession';

interface RepositoriesViewProps {
  session: RepositorySession;
  homeDir: string | null;
  onOpenRepository: () => void;
  onOpenRecent: (path: string) => void;
}

/**
 * Start screen. The layout is a commit graph: one vertical branch line with
 * the next commit (the violet ring) next to the product name, and either the
 * onboarding steps or the recent repositories as nodes below it.
 */
export function RepositoriesView({
  session,
  homeDir,
  onOpenRepository,
  onOpenRecent,
}: RepositoriesViewProps) {
  const { t } = useI18n();
  const { failure, pending, recent, repository } = session;
  // Refresh failures are shown in the workspace, unless they closed the repository.
  const visibleFailure = failure?.action === 'refresh' && repository ? null : failure;
  const failedRecent = visibleFailure?.path
    ? recent.find((entry) => entry.path === visibleFailure.path)
    : undefined;
  const busy = pending === 'pick' || pending === 'open';

  return (
    <div className="h-full overflow-y-auto">
      <div className="mx-auto flex min-h-full w-full max-w-[640px] flex-col justify-center px-10 py-14">
        <div className="relative">
          <span
            aria-hidden="true"
            className="absolute top-[-56px] bottom-0 left-6 w-px -translate-x-1/2 bg-linear-to-b from-transparent via-line-strong via-15% to-line"
          />

          <header className="grid grid-cols-[48px_minmax(0,1fr)] items-start">
            <NextCommitRing />
            <div>
              <h1 className="font-condensed text-display font-semibold tracking-[-0.03em] text-fg">
                Commitly
              </h1>
              <p className="mt-1 text-lg text-fg">{t('app.tagline')}</p>
              <p className="mt-3 max-w-[52ch] text-base text-fg-muted">{t('welcome.intro')}</p>
              <div className="mt-6 flex items-center gap-3">
                <Button
                  variant="primary"
                  loading={busy}
                  onClick={onOpenRepository}
                  aria-keyshortcuts={ariaKeyShortcut('O')}
                  trailing={<Kbd className="ml-1">{formatShortcut('O')}</Kbd>}
                >
                  {busy ? t('welcome.opening') : t('welcome.open')}
                </Button>
              </div>
            </div>
          </header>

          {visibleFailure ? (
            <div className="mt-6 grid grid-cols-[48px_minmax(0,1fr)]">
              <span aria-hidden="true" />
              <InlineAlert
                title={
                  visibleFailure.action === 'refresh' ? t('error.closedTitle') : t('error.title')
                }
                description={t(`error.${visibleFailure.error.code}`)}
                details={visibleFailure.error.message}
                detailsLabel={t('error.details')}
                actions={
                  <>
                    {failedRecent ? (
                      <Button
                        size="sm"
                        onClick={() => {
                          session.removeRecent(failedRecent.path);
                        }}
                      >
                        {t('error.removeRecent')}
                      </Button>
                    ) : null}
                    <Button size="sm" onClick={session.dismissFailure}>
                      {t('error.dismiss')}
                    </Button>
                  </>
                }
              />
            </div>
          ) : null}

          {recent.length > 0 ? (
            <RecentRepositories
              entries={recent}
              homeDir={homeDir}
              disabled={busy}
              onOpen={onOpenRecent}
              onRemove={session.removeRecent}
            />
          ) : (
            <OnboardingSteps />
          )}

          <p className="mt-12 grid grid-cols-[48px_minmax(0,1fr)] text-xs text-fg-faint">
            <span aria-hidden="true" />
            <span className="max-w-[60ch]">{t('welcome.privacy')}</span>
          </p>
        </div>
      </div>
    </div>
  );
}

/** The next commit to make. Drawn once on load; static with reduced motion. */
function NextCommitRing() {
  return (
    <span aria-hidden="true" className="flex h-10 items-center justify-center">
      <svg viewBox="0 0 28 28" className="size-7 overflow-visible">
        <circle cx="14" cy="14" r="13" fill="var(--canvas)" />
        <circle
          cx="14"
          cy="14"
          r="10"
          fill="none"
          stroke="var(--accent)"
          strokeWidth="3"
          pathLength="1"
          transform="rotate(-90 14 14)"
          className="animate-draw-ring [stroke-dasharray:1]"
        />
      </svg>
    </span>
  );
}

function OnboardingSteps() {
  const { t } = useI18n();
  const steps = [t('welcome.step1'), t('welcome.step2'), t('welcome.step3')];
  return (
    <section aria-labelledby="onboarding-title" className="mt-12">
      <h2
        id="onboarding-title"
        className="grid grid-cols-[48px_minmax(0,1fr)] text-sm font-medium text-fg-muted"
      >
        <span aria-hidden="true" />
        {t('welcome.stepsTitle')}
      </h2>
      <ol className="mt-3 space-y-3">
        {steps.map((step, index) => (
          <li key={step} className="grid grid-cols-[48px_minmax(0,1fr)] items-center">
            <span aria-hidden="true" className="flex justify-center">
              <span className="size-2.5 rounded-full border-[1.5px] border-line-strong bg-canvas" />
            </span>
            <span className="text-base text-fg">
              <span className="mr-2 text-fg-faint tabular-nums">{index + 1}.</span>
              {step}
            </span>
          </li>
        ))}
      </ol>
    </section>
  );
}

interface RecentRepositoriesProps {
  entries: RecentRepository[];
  homeDir: string | null;
  disabled: boolean;
  onOpen: (path: string) => void;
  onRemove: (path: string) => void;
}

function RecentRepositories({
  entries,
  homeDir,
  disabled,
  onOpen,
  onRemove,
}: RecentRepositoriesProps) {
  const { t, locale } = useI18n();
  // Captured once per mount: relative times do not need to tick live here.
  const [now] = useState(() => Date.now());

  return (
    <section aria-labelledby="recent-title" className="mt-12">
      <h2
        id="recent-title"
        className="grid grid-cols-[48px_minmax(0,1fr)] text-sm font-medium text-fg-muted"
      >
        <span aria-hidden="true" />
        {t('welcome.recentTitle')}
      </h2>
      <ul className="mt-2">
        {entries.map((entry) => (
          <li key={entry.path} className="group grid grid-cols-[48px_minmax(0,1fr)] items-center">
            <span aria-hidden="true" className="flex justify-center">
              <span className="size-2 rounded-full bg-fg-faint transition-colors duration-150 group-hover:bg-accent group-has-focus-visible:bg-accent" />
            </span>
            <div className="flex min-w-0 items-center gap-1 rounded-control transition-colors duration-150 group-hover:bg-raised">
              <button
                type="button"
                disabled={disabled}
                aria-label={t('welcome.recentOpen', { name: entry.name })}
                onClick={() => {
                  onOpen(entry.path);
                }}
                className="flex min-w-0 flex-1 items-baseline gap-3 rounded-control px-3 py-2 text-left disabled:opacity-50"
              >
                <span className="shrink-0 text-base font-medium text-fg">{entry.name}</span>
                <span
                  className="min-w-0 flex-1 truncate font-mono text-xs text-fg-muted"
                  title={entry.path}
                >
                  {abbreviateHome(entry.path, homeDir)}
                </span>
                <span className="shrink-0 text-xs text-fg-faint">
                  {formatRelativeTime(entry.lastOpenedAt, now, locale)}
                </span>
              </button>
              <button
                type="button"
                aria-label={t('welcome.recentRemove', { name: entry.name })}
                title={t('welcome.recentRemove', { name: entry.name })}
                onClick={() => {
                  onRemove(entry.path);
                }}
                className={cn(
                  'mr-1 flex size-7 shrink-0 items-center justify-center rounded-control text-fg-faint',
                  'opacity-0 transition-opacity duration-150 group-hover:opacity-100 focus-visible:opacity-100 hover:bg-pressed hover:text-fg',
                )}
              >
                <X aria-hidden="true" className="size-3.5" />
              </button>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}
