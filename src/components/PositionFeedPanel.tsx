import { useEffect, useMemo, useState } from 'react';
import type { ReactElement } from 'react';
import type { MarketPositionSnapshot } from '../types/opportunity';

type PositionFeedPanelProps = {
  marketLabel: string | null;
  rows: MarketPositionSnapshot[];
  loading: boolean;
  error: string | null;
  selectedUserAddress: string | null;
  focusRowRequest: { rowKey: string; nonce: number } | null;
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

function gapClass(d: number): string {
  if (d <= 0) return 'gap-cell gap-cell--critical';
  if (d <= 0.03) return 'gap-cell gap-cell--high';
  if (d <= 0.08) return 'gap-cell gap-cell--mid';
  return 'gap-cell';
}

function formatGap(value: number): string {
  if (value <= 0) return (value * 100).toFixed(1) + ' pts';
  return '+' + (value * 100).toFixed(1) + ' pts';
}

export function PositionFeedPanel({
  marketLabel,
  rows,
  loading,
  error,
  selectedUserAddress,
  focusRowRequest,
  onSelect,
}: PositionFeedPanelProps): ReactElement {
  const [showAll, setShowAll] = useState(false);

  const hotRows = rows.filter((r) => r.status === 'review' || r.status === 'watch');
  const selectedRowKey = useMemo(() => {
    const selected = rows.find(
      (row) => row.userAddress.toLowerCase() === (selectedUserAddress ?? '').toLowerCase(),
    );

    if (!selected) return null;
    return `${selected.marketUniqueKey}:${selected.userAddress.toLowerCase()}`;
  }, [rows, selectedUserAddress]);

  useEffect(() => {
    if (!selectedRowKey || showAll) return;

    const selectedIsHidden = !hotRows.some(
      (row) => `${row.marketUniqueKey}:${row.userAddress.toLowerCase()}` === selectedRowKey,
    );

    if (selectedIsHidden) {
      setShowAll(true);
    }
  }, [hotRows, selectedRowKey, showAll]);

  const visibleRows = showAll ? rows : hotRows;

  useEffect(() => {
    if (!focusRowRequest || loading) return;

    const row = document.querySelector<HTMLElement>(`[data-row-key="${focusRowRequest.rowKey}"]`);
    if (!row) return;

    row.scrollIntoView({ behavior: 'smooth', block: 'center' });
  }, [focusRowRequest, loading, visibleRows]);

  return (
    <section className="panel" id="borrower-board">
      <div className="panel__header">
        <div>
          <h2>Borrower Board</h2>
          <p>
            {marketLabel
              ? marketLabel + ' — sorted by proximity to LLTV'
              : 'Select a market above.'}
          </p>
        </div>
        {rows.length > 0 && (
          <button className="filter-toggle" onClick={() => setShowAll((v) => !v)}>
            {showAll ? 'Showing all ' + rows.length : 'Review/Watch only (' + hotRows.length + ')'}
          </button>
        )}
      </div>

      {loading ? (
        <div className="empty-state">Loading borrower positions…</div>
      ) : error ? (
        <div className="empty-state">{error}</div>
      ) : visibleRows.length === 0 ? (
        <div className="empty-state">
          {rows.length > 0
            ? 'No review or watch positions. Toggle to see all observed rows.'
            : 'No borrower positions found for this market.'}
        </div>
      ) : (
        <div className="table-wrap">
          <table className="market-feed-table">
            <thead>
              <tr>
                <th>Borrower</th>
                <th>Borrow</th>
                <th>Collateral</th>
                <th>LTV</th>
                <th>LLTV</th>
                <th>Gap</th>
                <th>Status</th>
              </tr>
            </thead>
            <tbody>
              {visibleRows.map((row) => {
                const selected =
                  row.userAddress.toLowerCase() === (selectedUserAddress ?? '').toLowerCase();
                const noCollateral = row.collateralUsd <= 0;
                const rowClass = [selected ? 'is-selected' : '', noCollateral ? 'row-warn' : '']
                  .filter(Boolean)
                  .join(' ');

                return (
                  <tr
                    key={row.marketUniqueKey + ':' + row.userAddress}
                    data-row-key={`${row.marketUniqueKey}:${row.userAddress.toLowerCase()}`}
                    className={rowClass || undefined}
                    onClick={() => onSelect(row)}
                  >
                    <td>
                      <div className="table-primary addr">{row.userAddress}</div>
                    </td>
                    <td>{formatUsd(row.borrowAssetsUsd)}</td>
                    <td className={noCollateral ? 'cell-warn' : ''}>
                      {noCollateral ? '—' : formatUsd(row.collateralUsd)}
                    </td>
                    <td>{formatPercent(row.ltvProxy)}</td>
                    <td>{formatPercent(row.lltv)}</td>
                    <td className={gapClass(row.distanceToLltv)}>
                      {formatGap(row.distanceToLltv)}
                    </td>
                    <td>
                      <span className={'status-pill status-pill--' + row.status}>{row.status}</span>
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
