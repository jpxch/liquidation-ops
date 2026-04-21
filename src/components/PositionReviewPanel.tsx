import type { ReactElement } from 'react';
import type {
  AssistantStatus,
  MarketPositionSnapshot,
  MorphoPositionConfirmation,
  PrivateExecutionAttempt,
  PositionReviewExplanation,
} from '../types/opportunity';
import { describePhase4Route, isPhase4CompatibleConfirmation } from '../lib/phase4';

type PositionReviewPanelProps = {
  assistantStatus: AssistantStatus | null;
  position: MarketPositionSnapshot | null;
  explanation: PositionReviewExplanation | null;
  explanationSource: 'live' | 'fallback' | null;
  explanationNote: string | null;
  loading: boolean;
  confirmation: MorphoPositionConfirmation | null;
  confirmationLoading: boolean;
  confirmationError: string | null;
  privateExecution: PrivateExecutionAttempt | null;
  privateExecutionLoading: boolean;
  privateExecutionError: string | null;
  onSubmitPrivateExecution: () => void;
  onRetryPrivateExecution: () => void;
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
  assistantStatus,
  position,
  explanation,
  explanationSource,
  explanationNote,
  loading,
  confirmation,
  confirmationLoading,
  confirmationError,
  privateExecution,
  privateExecutionLoading,
  privateExecutionError,
  onSubmitPrivateExecution,
  onRetryPrivateExecution,
}: PositionReviewPanelProps): ReactElement {
  const loanSymbol = confirmation?.loanAsset.symbol ?? null;
  const collateralSymbol = confirmation?.collateralAsset.symbol ?? null;
  const routeSupported = isPhase4CompatibleConfirmation(confirmation);
  const privateExecutionReady = routeSupported && (confirmation?.liquidationLiveThisBlock ?? false);
  const canRetry =
    privateExecution !== null &&
    ['simulationFailed', 'expired', 'reverted'].includes(privateExecution.status);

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
                <p className="candidate-search-banner__meta">
                  Route: {describePhase4Route({
                    uniqueKey: confirmation.marketUniqueKey,
                    market: `${collateralSymbol ?? 'Collateral'} / ${loanSymbol ?? 'Debt'}`,
                    loanAssetSymbol: loanSymbol ?? '',
                    collateralAssetSymbol: collateralSymbol ?? '',
                    borrowAssetsUsd: 0,
                    supplyAssetsUsd: 0,
                    liquidityAssetsUsd: 0,
                    utilization: 0,
                    lltv: confirmation.exactLltv,
                  })}
                  {routeSupported ? ' (supported)' : ' (unsupported for Phase 4 executor)'}
                </p>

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

          <section className="analysis-block private-execution-block">
            <div className="analysis-block__header">
              <h3>Private Submission</h3>
              <div className="private-execution-actions">
                <button
                  className="filter-toggle"
                  onClick={onSubmitPrivateExecution}
                  disabled={!privateExecutionReady || privateExecutionLoading}
                >
                {privateExecutionLoading ? 'Submitting…' : 'Submit Privately'}
                </button>
                <button
                  className="filter-toggle"
                  onClick={onRetryPrivateExecution}
                  disabled={!canRetry || privateExecutionLoading}
                >
                  {privateExecutionLoading ? 'Retrying…' : 'Retry'}
                </button>
              </div>
            </div>

            {privateExecutionError ? (
              <p className="muted-warning">{privateExecutionError}</p>
            ) : privateExecution ? (
              <>
                <p>{privateExecution.summary}</p>

                <div className="raw-chain-grid private-execution-grid">
                  <span>Attempt</span>
                  <strong>{privateExecution.attemptNumber}</strong>
                  <span>Status</span>
                  <strong>{privateExecution.status}</strong>
                  <span>Route</span>
                  <strong>{privateExecution.route}</strong>
                  <span>Relay</span>
                  <strong>{privateExecution.relay}</strong>
                  <span>Retry Of</span>
                  <strong>{privateExecution.retryOfTxHash ?? '—'}</strong>
                  <span>Executor</span>
                  <strong>{privateExecution.executor}</strong>
                  <span>Tx Hash</span>
                  <strong>{privateExecution.txHash ?? 'not submitted'}</strong>
                  <span>Current Block</span>
                  <strong>{privateExecution.currentBlockNumber}</strong>
                  <span>Expiry</span>
                  <strong>{privateExecution.maxBlockNumber ?? 'n/a'}</strong>
                </div>
              </>
            ) : (
                <p>
                  {privateExecutionReady
                    ? 'Submit the Phase 4 executor through Flashbots private transaction flow.'
                    : routeSupported
                      ? 'Private submission is enabled only when the borrower is live on the current block.'
                      : 'This market is outside the current Phase 4 route lock. Stay with WETH debt plus supported LST collateral.'}
                </p>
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
            <div className="analysis-block__header">
              <h3>AI Verdict</h3>
              <span
                className={`assistant-chip assistant-chip--small${
                  explanationSource === 'live' ? ' assistant-chip--live' : ''
                }`}
              >
                {explanationSource === 'live'
                  ? `Live AI${assistantStatus?.model ? ` · ${assistantStatus.model}` : ''}`
                  : 'Fallback'}
              </span>
            </div>
            {explanationNote ? <p className="assistant-note assistant-note--inline">{explanationNote}</p> : null}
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
