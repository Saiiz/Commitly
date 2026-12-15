import type { ButtonHTMLAttributes, ReactNode } from 'react';

import { cn } from '@/lib/format';
import { ariaKeyShortcut, formatShortcut } from '@/lib/platform';

import { Spinner } from './Spinner';
import { Tooltip } from './Tooltip';

interface IconButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'aria-label'> {
  /** Accessible name, also shown as tooltip. */
  label: string;
  /** Key used with ⌘/Ctrl, for example `R`. */
  shortcutKey?: string;
  tooltipSide?: 'right' | 'bottom';
  loading?: boolean;
  children: ReactNode;
}

export function IconButton({
  label,
  shortcutKey,
  tooltipSide = 'bottom',
  loading = false,
  className,
  disabled,
  children,
  type = 'button',
  ...rest
}: IconButtonProps) {
  return (
    <Tooltip
      label={label}
      shortcut={shortcutKey ? formatShortcut(shortcutKey) : undefined}
      side={tooltipSide}
    >
      <button
        type={type}
        aria-label={label}
        aria-keyshortcuts={shortcutKey ? ariaKeyShortcut(shortcutKey) : undefined}
        aria-busy={loading || undefined}
        disabled={disabled === true || loading}
        className={cn(
          'inline-flex size-8 items-center justify-center rounded-control text-fg-muted',
          'transition-[background-color,color] duration-150 hover:bg-raised hover:text-fg',
          'disabled:pointer-events-none disabled:opacity-50',
          className,
        )}
        {...rest}
      >
        {loading ? <Spinner /> : children}
      </button>
    </Tooltip>
  );
}
