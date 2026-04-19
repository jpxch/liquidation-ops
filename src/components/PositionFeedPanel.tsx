import type { MarketPositionSnapshot } from '../types/opportunity';

type PositionFeedPanelProps = {
  marketLabel: string | null;
  rows: MarketPositionSnapshot[];
  loading: boolean;
  error: string | null;
  selectedUserAddress: string | null;
  onSelect: (position: MarketPositionSnapshot) => void;
};

function formatUsd(value: number): string {
  return new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    maximumFractionDigits: 0,
  }).format(value);
}

function formatPercent(value: number): string {
  return `${(value * 100).toFixed(1)}%`;
}

function formatGap(value: number): string {
  const sign = value < 0 ? '' : '+';
  return `${sign}${(value * 100).toFixed(1)} pts`;
}

function formatStatus(status: MarketPositionSnapshot['status']): string {
  switch (status) {
    case 'review':
      return 'Review';
    case 'watch':
      return 'Watch';
    case 'observed':
      return 'Observed';
    default:
      return status;
  }
}

export function PositionFeedPanel({
  marketLabel,
  rows,
  loading,
  error,
  selectedUserAddress,
  onSelect,
}: PositionFeedPanelProps): JSX.Element {
  return (
    <section className="panel">
      <div className="panel__header">
        <div>
          <h2>Borrower Review Board</h2>
          <p>
            {marketLabel
              ? `Borrower-style positions for ${marketLabel}, ranked by proxy risk.`
              : 'Select a market to inspect borrower positions.'}
          </p>
        </div>
      </div>

      {loading ? (
        <div className="empty-state">Loading borrower positions…</div>
      ) : error ? (
        <div className="empty-state">{error}</div>
      ) : rows.length === 0 ? (
        <div className="empty-state">
          No borrower positions were found in the sampled indexed results.
        </div>
      ) : (
        <div className="table-wrap">
          <table className="market-feed-table">
            <thead>
              <tr>
                <th>User</th>
                <th>Borrow USD</th>
                <th>Collateral USD</th>
                <th>LTV Proxy</th>
                <th>LLTV</th>
                <th>Gap</th>
                <th>Status</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => {
                const selected =
                  row.userAddress.toLowerCase() === (selectedUserAddress ?? '').toLowerCase();

                return (
                  <tr
                    key={`${row.marketUniqueKey}:${row.userAddress}`}
                    className={selected ? 'is-selected' : undefined}
                    onClick={() => onSelect(row)}
                  >
                    <td>
                      <div className="table-primary">{row.userAddress}</div>
                      <div className="table-secondary">{row.statusReason}</div>
                    </td>
                    <td>{formatUsd(row.borrowAssetsUsd)}</td>
                    <td>{formatUsd(row.collateralUsd)}</td>
                    <td>{formatPercent(row.ltvProxy)}</td>
                    <td>{formatPercent(row.lltv)}</td>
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
