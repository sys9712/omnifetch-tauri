import type { ReactNode } from 'react';

export function AmbientBackdrop({ children }: { children: ReactNode }) {
  return (
    <div className="omni-backdrop relative flex min-h-screen w-full flex-col overflow-x-hidden">
      {children}
    </div>
  );
}

export function OmniCard({
  children,
  className = '',
}: {
  children: ReactNode;
  className?: string;
}) {
  return <div className={`omni-card ${className}`}>{children}</div>;
}
