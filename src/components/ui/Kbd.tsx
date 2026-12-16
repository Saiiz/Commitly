import { cn } from '@/lib/format';

export function Kbd({ children, className }: { children: string; className?: string }) {
  return (
    <kbd
      className={cn(
        'inline-flex h-5 min-w-5 items-center justify-center rounded-[4px] border border-current/20 px-1 font-sans text-xs leading-none opacity-80',
        className,
      )}
    >
      {children}
    </kbd>
  );
}
