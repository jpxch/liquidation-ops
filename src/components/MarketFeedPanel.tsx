import { useMemo, useState } from 'react';
import type { ReactElement } from 'react';
import type { MarketSnapshot } from '../types/opportunity';
import { isPhase4CompatibleMarket } from '../lib/phase4';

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
  const [showAll, setShowAll] = useState(false);
  const compatibleRows = useMemo(() => rows.filter(isPhase4CompatibleMarket), [rows]);
  const visibleRows = showAll ? rows : compatibleRows;

  return (
    <section className="panel market-feed-panel">
      <div className="panel__header">
        <div>
          <h2>Live Morpho Market Feed</h2>
          <p>
            {showAll
              ? 'Real discovery data from the Morpho API.'
              : 'Phase 4-compatible markets only: supported collateral into WETH.'}
          </p>
        </div>
        {rows.length > 0 ? (
          <button className="filter-toggle" onClick={() => setShowAll((value) => !value)}>
            {showAll
              ? `Showing all ${rows.length}`
              : `Phase 4 only (${compatibleRows.length}/${rows.length})`}
          </button>
        ) : null}
      </div>

      {loading ? (
        <div className="empty-state">Loading markets…</div>
      ) : error ? (
        <div className="empty-state">{error}</div>
      ) : visibleRows.length === 0 ? (
        <div className="empty-state">
          {rows.length > 0
            ? 'No Phase 4-compatible markets were found in the current feed.'
            : 'No markets found.'}
        </div>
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
              {visibleRows.map((row) => {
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
