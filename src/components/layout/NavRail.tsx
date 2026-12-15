import type { LucideIcon } from 'lucide-react';

import { CommitlyMark } from '@/components/brand/CommitlyMark';
import { Tooltip } from '@/components/ui/Tooltip';
import { cn } from '@/lib/format';
import { ariaKeyShortcut, formatShortcut } from '@/lib/platform';

export interface NavItem<T extends string> {
  id: T;
  label: string;
  icon: LucideIcon;
  /** Key used with ⌘/Ctrl, for example `O`. */
  shortcutKey?: string;
}

interface NavRailProps<T extends string> {
  label: string;
  items: readonly NavItem<T>[];
  footerItems: readonly NavItem<T>[];
  current: T;
  onNavigate: (id: T) => void;
}

export function NavRail<T extends string>({
  label,
  items,
  footerItems,
  current,
  onNavigate,
}: NavRailProps<T>) {
  const renderItem = (item: NavItem<T>) => (
    <li key={item.id}>
      <NavButton item={item} active={item.id === current} onSelect={onNavigate} />
    </li>
  );

  return (
    <nav
      aria-label={label}
      className="flex h-full w-[60px] shrink-0 flex-col items-center border-r border-line bg-surface pt-3 pb-3"
    >
      <div className="mb-5 flex size-10 items-center justify-center">
        <CommitlyMark className="size-7" />
      </div>
      <ul className="flex flex-col gap-1.5">{items.map(renderItem)}</ul>
      <ul className="mt-auto flex flex-col gap-1.5">{footerItems.map(renderItem)}</ul>
    </nav>
  );
}

function NavButton<T extends string>({
  item,
  active,
  onSelect,
}: {
  item: NavItem<T>;
  active: boolean;
  onSelect: (id: T) => void;
}) {
  const Icon = item.icon;
  return (
    <Tooltip
      label={item.label}
      shortcut={item.shortcutKey ? formatShortcut(item.shortcutKey) : undefined}
      side="right"
    >
      <button
        type="button"
        aria-label={item.label}
        aria-current={active ? 'page' : undefined}
        aria-keyshortcuts={item.shortcutKey ? ariaKeyShortcut(item.shortcutKey) : undefined}
        onClick={() => {
          onSelect(item.id);
        }}
        className={cn(
          'relative flex size-10 items-center justify-center rounded-[8px] transition-colors duration-150',
          // Active item: a commit node sits on the rail edge.
          "before:absolute before:top-1/2 before:-left-2 before:size-1.5 before:-translate-y-1/2 before:rounded-full before:bg-accent before:opacity-0 before:transition-opacity before:content-['']",
          active
            ? 'bg-raised text-accent-text before:opacity-100'
            : 'text-fg-muted hover:bg-raised hover:text-fg',
        )}
      >
        <Icon aria-hidden="true" className="size-[18px]" strokeWidth={1.75} />
      </button>
    </Tooltip>
  );
}
