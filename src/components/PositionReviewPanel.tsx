import type { ReactElement } from 'react';
import type {
  MarketPositionSnapshot,
  MorphoPositionConfirmation,
  PositionReviewExplanation,
} from '../types/opportunity';

type PositionReviewPanelProps = {
  position: MarketPositionSnapshot | null;
  explanation: PositionReviewExplanation | null;
  loading: boolean;
  confirmation: MorphoPositionConfirmation | null;
  confirmationLoading: boolean;
  confirmationError: string | null;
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

function formatOptionalPercent(value: number | null): string {
  return value === null ? 'n/a' : formatPercent(value);
}

function formatTokenAmount(value: number | null, symbol: string | null): string {
  if (value === null) return 'n/a';

  return `${new Intl.NumberFormat('en-US', {
    maximumFractionDigits: value >= 100 ? 2 : 6,
  }).format(value)} ${symbol ?? ''}`.trim();
}

function formatGap(value: number): string {
  const sign = value < 0 ? '' : '+';
  return `${sign}${(value * 100).toFixed(2)} pts`;
}

export function PositionReviewPanel({
  position,
  explanation,
  loading,
  confirmation,
  confirmationLoading,
  confirmationError,
}: PositionReviewPanelProps): ReactElement {
  const loanSymbol = confirmation?.loanAsset.symbol ?? null;
  const collateralSymbol = confirmation?.collateralAsset.symbol ?? null;

  return (
    <aside className="panel ai-panel">
      <div className="panel__header">
        <div>
          <h2>Exact Position Review</h2>
          <p>Indexed discovery, then pinned on-chain confirmation.</p>
        </div>
      </div>

      {!position ? (
        <div className="empty-state">Select a borrower row to inspect it.</div>
      ) : loading ? (
        <div className="empty-state">Reviewing borrower…</div>
      ) : (
        <div className="ai-panel__body">
          <div className="ltv-bar-wrap">
            <div className="ltv-bar__labels">
              <span>LTV {formatPercent(position.ltvProxy)}</span>
              <span>LLTV {formatPercent(position.lltv)}</span>
            </div>
            <div className="ltv-bar__track">
              <div
                className={(() => {
                  const r = position.ltvProxy / (position.lltv || 1);
                  if (r >= 1) return 'ltv-bar__fill ltv-bar__fill--critical';
                  if (r >= 0.9) return 'ltv-bar__fill ltv-bar__fill--high';
                  if (r >= 0.7) return 'ltv-bar__fill ltv-bar__fill--mid';
                  return 'ltv-bar__fill';
                })()}
                style={{
                  width: Math.min((position.ltvProxy / (position.lltv || 1)) * 100, 100) + '%',
                }}
              />
            </div>
          </div>

          <section className="analysis-block onchain-confirmation">
            <div className="analysis-block__header">
              <h3>On-chain confirmation</h3>
              {confirmation ? (
                <span
                  className={
                    confirmation.liquidationLiveThisBlock
                      ? 'status-pill status-pill--review'
                      : 'status-pill status-pill--observed'
                  }
                >
                  {confirmation.liquidationLiveThisBlock ? 'live' : 'not live'}
                </span>
              ) : null}
            </div>

            {confirmationLoading ? (
              <p>Fetching Morpho, oracle, debt, and collateral state…</p>
            ) : confirmationError ? (
              <p className="muted-warning">{confirmationError}</p>
            ) : confirmation ? (
              <>
                <p className="operator-line">{confirmation.operatorLine}</p>

                <div className="detail-grid detail-grid--compact">
                  <div className="detail-card">
                    <span className="detail-label">Exact LTV</span>
                    <strong>{formatOptionalPercent(confirmation.exactLtv)}</strong>
                  </div>
                  <div className="detail-card">
                    <span className="detail-label">Exact LLTV</span>
                    <strong>{formatPercent(confirmation.exactLltv)}</strong>
                  </div>
                  <div className="detail-card">
                    <span className="detail-label">Debt</span>
                    <strong>
                      {formatTokenAmount(confirmation.debtState.borrowAssets, loanSymbol)}
                    </strong>
                  </div>
                  <div className="detail-card">
                    <span className="detail-label">Collateral</span>
                    <strong>
                      {formatTokenAmount(
                        confirmation.collateralState.collateralAssets,
                        collateralSymbol,
                      )}
                    </strong>
                  </div>
                  <div className="detail-card">
                    <span className="detail-label">Seize est.</span>
                    <strong>
                      {formatTokenAmount(
                        confirmation.preliminarySeizeProfit.seizeCollateralAssets,
                        collateralSymbol,
                      )}
                    </strong>
                  </div>
                  <div className="detail-card">
                    <span className="detail-label">Gross profit est.</span>
                    <strong>
                      {formatTokenAmount(
                        confirmation.preliminarySeizeProfit.grossProfitLoanAssets,
                        loanSymbol,
                      )}
                    </strong>
                  </div>
                </div>

                <div className="raw-chain-grid">
                  <span>Block</span>
                  <strong>{confirmation.blockNumber}</strong>
                  <span>Oracle</span>
                  <strong>{confirmation.marketParams.oracle}</strong>
                  <span>Oracle price</span>
                  <strong>{confirmation.oraclePriceInput.priceRaw}</strong>
                  <span>IRM</span>
                  <strong>{confirmation.marketParams.irm}</strong>
                </div>
              </>
            ) : (
              <p>No on-chain confirmation yet.</p>
            )}
          </section>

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
            <h3>Status Reason</h3>
            <p>{position.statusReason}</p>
          </section>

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
