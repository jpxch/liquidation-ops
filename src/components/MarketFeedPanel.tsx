import type { ReactElement } from 'react';
import type { MarketSnapshot } from '../types/opportunity';

type MarketFeedPanelProps = {
  rows: MarketSnapshot[];
  loading: boolean;
  error: string | null;
  selectedKey: string | null;
  onSelect: (market: MarketSnapshot) => void;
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

export function MarketFeedPanel({
  rows,
  loading,
  error,
  selectedKey,
  onSelect,
}: MarketFeedPanelProps): ReactElement {
  return (
    <section className="panel market-feed-panel">
      <div className="panel__header">
        <div>
          <h2>Live Morpho Market Feed</h2>
          <p>Real discovery data from the Morpho API.</p>
        </div>
      </div>

      {loading ? (
        <div className="empty-state">Loading markets…</div>
      ) : error ? (
        <div className="empty-state">{error}</div>
      ) : (
        <div className="table-wrap">
          <table className="market-feed-table">
            <thead>
              <tr>
                <th>Market</th>
                <th>Borrow USD</th>
                <th>Supply USD</th>
                <th>Liquidity USD</th>
                <th>Utilization</th>
                <th>LLTV</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => {
                const selected = row.uniqueKey === selectedKey;

                return (
                  <tr
                    key={row.uniqueKey}
                    className={selected ? 'is-selected' : undefined}
                    onClick={() => onSelect(row)}
                  >
                    <td>
                      <div className="table-primary">{row.market}</div>
                      <div className="table-secondary">{row.uniqueKey}</div>
                    </td>
                    <td>{formatUsd(row.borrowAssetsUsd)}</td>
                    <td>{formatUsd(row.supplyAssetsUsd)}</td>
                    <td>{formatUsd(row.liquidityAssetsUsd)}</td>
                    <td>{formatPercent(row.utilization)}</td>
                    <td>{formatPercent(row.lltv)}</td>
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
