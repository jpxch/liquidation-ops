import type { ReactElement } from 'react';
import type { Opportunity } from '../types/opportunity';

type OpportunityTableProps = {
  rows: Opportunity[];
  selectedId: string | null;
  onSelect: (id: string) => void;
};

function formatUsd(value: number): string {
  return new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    maximumFractionDigits: 2,
  }).format(value);
}

function formatStatus(status: Opportunity['status']): string {
  switch (status) {
    case 'actionable':
      return 'Actionable';
    case 'watch':
      return 'Watch';
    case 'risky':
      return 'Risky';
    default:
      return status;
  }
}

function formatPercent(value: number): string {
  return `${(value * 100).toFixed(2)}%`;
}

function formatGap(value: number): string {
  const sign = value < 0 ? '' : '+';
  return `${sign}${(value * 100).toFixed(2)} pts`;
}

export function OpportunityTable({
  rows,
  selectedId,
  onSelect,
}: OpportunityTableProps): ReactElement {
  return (
    <section className="panel">
      <div className="panel__header">
        <div>
          <h2>Live Opportunities</h2>
          <p>Live indexed Phase 4 borrowers ranked by proximity to LLTV.</p>
        </div>
      </div>

      {rows.length === 0 ? (
        <div className="empty-state">No live indexed borrowers are near the Phase 4 route lock right now.</div>
      ) : (
      <div className="table-wrap">
        <table className="opportunity-table">
          <thead>
            <tr>
              <th>Market</th>
              <th>Borrower</th>
              <th>Borrow USD</th>
              <th>LTV</th>
              <th>Gap</th>
              <th>Status</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => {
              const selected = row.id === selectedId;

              return (
                <tr
                  key={row.id}
                  className={selected ? 'is-selected' : undefined}
                  onClick={() => onSelect(row.id)}
                >
                  <td>
                    <div className="table-primary">{row.market}</div>
                    <div className="table-secondary">
                      {row.collateralAsset} → {row.debtAsset}
                    </div>
                  </td>
                  <td>{row.borrower}</td>
                  <td>{formatUsd(row.borrowUsd)}</td>
                  <td>{formatPercent(row.ltvProxy)}</td>
                  <td>{formatGap(row.distanceToLltv)}</td>
                  <td>
                    <span className={`status-pill status-pill--${row.status}`}>
                      {formatStatus(row.status)}
                    </span>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      )}
    </section>
  );
}
