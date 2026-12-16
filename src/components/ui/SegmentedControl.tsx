import { useId } from 'react';

import { cn } from '@/lib/format';

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
}

interface SegmentedControlProps<T extends string> {
  /** Accessible name of the radio group. */
  label: string;
  value: T;
  options: readonly SegmentedOption<T>[];
  onChange: (value: T) => void;
}

/**
 * A row of mutually exclusive choices built on native radio inputs, which
 * gives arrow-key navigation and screen reader semantics for free.
 */
export function SegmentedControl<T extends string>({
  label,
  value,
  options,
  onChange,
}: SegmentedControlProps<T>) {
  const name = useId();
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className="inline-flex shrink-0 rounded-[8px] border border-line bg-canvas p-0.5"
    >
      {options.map((option) => (
        <label key={option.value} className="relative">
          <input
            type="radio"
            name={name}
            value={option.value}
            checked={option.value === value}
            onChange={() => {
              onChange(option.value);
            }}
            className="peer sr-only"
          />
          <span
            className={cn(
              'flex h-7 items-center rounded-control px-3 text-sm whitespace-nowrap text-fg-muted transition-colors duration-150',
              'hover:text-fg peer-checked:bg-raised peer-checked:text-fg peer-checked:shadow-[0_0_0_1px_var(--line-strong)]',
              'peer-focus-visible:outline-2 peer-focus-visible:outline-offset-1 peer-focus-visible:outline-accent',
            )}
          >
            {option.label}
          </span>
        </label>
      ))}
    </div>
  );
}
