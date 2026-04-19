import type { ReactElement } from 'react';

type StatCardProps = {
  label: string;
  value: string;
  accent?: 'default' | 'good' | 'warn';
};

export function StatCard({ label, value, accent = 'default' }: StatCardProps): ReactElement {
  return (
    <article className={`stat-card stat-card--${accent}`}>
      <p className="stat-card__label">{label}</p>
      <p className="stat-card__value">{value}</p>
    </article>
  );
}
