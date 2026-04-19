import type { MarketPositionSnapshot, PositionReviewExplanation } from '../types/opportunity';

type PositionReviewPanelProps = {
  position: MarketPositionSnapshot | null;
  explanation: PositionReviewExplanation | null;
  loading: boolean;
};

function formatUsd(value: number): string {
  return new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    maximumFractionDigits: 2,
  }).format(value);
}

function formatPercent(value: number): string {
  return `${(value * 100).toFixed(2)}%`;
}

function formatGap(value: number): string {
  const sign = value < 0 ? '' : '+';
  return `${sign}${(value * 100).toFixed(2)} pts`;
}

export function PositionReviewPanel({
  position,
  explanation,
  loading,
}: PositionReviewPanelProps): JSX.Element {
  return (
    <aside className="panel ai-panel">
      <div className="panel__header">
        <div>
          <h2>Deterministic Position Review</h2>
          <p>Proxy math now. On-chain truth later.</p>
        </div>
      </div>

      {!position ? (
        <div className="empty-state">Select a borrower row to inspect it.</div>
      ) : loading ? (
        <div className="empty-state">Reviewing borrower…</div>
      ) : (
        <div className="ai-panel__body">
          <div className="detail-grid">
            <div className="detail-card">
              <span className="detail-label">Borrow USD</span>
              <strong>{formatUsd(position.borrowAssetsUsd)}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">Collateral USD</span>
              <strong>{formatUsd(position.collateralUsd)}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">LTV Proxy</span>
              <strong>{formatPercent(position.ltvProxy)}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">LLTV</span>
              <strong>{formatPercent(position.lltv)}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">Gap to LLTV</span>
              <strong>{formatGap(position.distanceToLltv)}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">User</span>
              <strong>{position.userAddress}</strong>
            </div>
          </div>

          <section className="analysis-block">
            <h3>Verdict</h3>
            <p>{explanation?.verdict ?? 'No verdict yet.'}</p>
          </section>

          <section className="analysis-block">
            <h3>Why it looks this way</h3>
            <p>{explanation?.narrative ?? 'No narrative yet.'}</p>
          </section>

          <section className="analysis-block">
            <h3>Primary risk</h3>
            <p>{explanation?.primaryRisk ?? 'No risk analysis yet.'}</p>
          </section>

          <section className="analysis-block">
            <h3>Recommended operator action</h3>
            <p>{explanation?.operatorAction ?? 'No recommendation yet.'}</p>
          </section>
        </div>
      )}
    </aside>
  );
}
