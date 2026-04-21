import type { ReactElement } from 'react';
import type {
  MarketPositionSnapshot,
  PreflightConfidence,
  PreflightResult,
  PreflightRiskFlag,
} from '../types/opportunity';

type PreflightPanelProps = {
  position: MarketPositionSnapshot | null;
  result: PreflightResult | null;
  loading: boolean;
  error: string | null;
  onRun: () => void;
};

function formatWeth(v: number | null): string {
  if (v === null) return 'n/a';
  const sign = v < 0 ? '-' : '';
  return `${sign}${Math.abs(v).toFixed(5)} WETH`;
}

function formatPercent(v: number): string {
  return `${(v * 100).toFixed(2)}%`;
}

function shortAddress(v: string): string {
  return v.length <= 12 ? v : `${v.slice(0, 6)}…${v.slice(-4)}`;
}

const FLAG_LABELS: Record<PreflightRiskFlag, string> = {
  positionNotLiquidatable: 'Position not liquidatable',
  unsupportedRoute: 'Unsupported route',
  insufficientNetProfit: 'Insufficient net profit',
  zeroDebtAmount: 'Zero debt amount',
  marketInactive: 'Market inactive',
  gasPriceFetchFailed: 'Gas price unavailable',
  collateralCapExceeded: 'Collateral cap exceeded',
  missingTokenDecimals: 'Missing token decimals',
  staleMarketState: 'Stale market state',
};

function ConfidenceBadge({ confidence }: { confidence: PreflightConfidence }): ReactElement {
  const cls = `preflight-confidence preflight-confidence--${confidence}`;
  const labels: Record<PreflightConfidence, string> = {
    high: 'HIGH',
    medium: 'MEDIUM',
    low: 'LOW',
    blocked: 'BLOCKED',
  };
  return <span className={cls}>{labels[confidence]}</span>;
}

function DecisionBadge({
  shouldExecute,
  confidence,
}: {
  shouldExecute: boolean;
  confidence: PreflightConfidence;
}): ReactElement {
  if (confidence === 'blocked') {
    return <div className="preflight-decision preflight-decision--blocked">BLOCKED</div>;
  }
  if (shouldExecute) {
    return <div className="preflight-decision preflight-decision--go">GO</div>;
  }
  return <div className="preflight-decision preflight-decision--hold">HOLD</div>;
}

export function PreflightPanel({
  position,
  result,
  loading,
  error,
  onRun,
}: PreflightPanelProps): ReactElement {
  const blockingFlags = result?.blockingFlags ?? [];
  const warningFlags = result?.riskFlags.filter((f) => !result.blockingFlags.includes(f)) ?? [];
  const loanSymbol = result?.loanAssetSymbol ?? 'WETH';

  return (
    <section className="panel preflight-panel">
      <div className="panel__header">
        <div>
          <h2>Preflight Check</h2>
          <p>
            {position
              ? `${shortAddress(position.userAddress)} — live gas estimate · net profit · GO / HOLD decision`
              : 'Select a borrower to run a preflight check.'}
          </p>
        </div>

        <button
          className="refresh-button refresh-button--accent"
          onClick={onRun}
          disabled={loading || !position}
        >
          {loading ? 'Analysing…' : result ? 'Refresh' : 'Run Preflight'}
        </button>
      </div>

      {error ? <div className="error-banner preflight-panel__error">{error}</div> : null}

      {!result && !loading ? (
        <div className="empty-state">
          {position ? 'Analysing position…' : 'Select a borrower to begin the preflight analysis.'}
        </div>
      ) : loading ? (
        <div className="empty-state">Fetching on-chain state and calculating net profit…</div>
      ) : result ? (
        <div className="preflight-panel__body">
          {/* ── Decision row ─────────────────────────────────────────── */}
          <div className="preflight-decision-row">
            <DecisionBadge shouldExecute={result.shouldExecute} confidence={result.confidence} />

            <div className="preflight-decision-row__detail">
              <div className="preflight-decision-row__reason">{result.decisionReason}</div>
              <div className="preflight-decision-row__meta">
                Block #{result.blockNumber} ·{' '}
                <span
                  className={
                    result.liquidatable
                      ? 'preflight-live-tag'
                      : 'preflight-live-tag preflight-live-tag--off'
                  }
                >
                  {result.liquidatable ? 'Liquidatable' : 'Not yet liquidatable'}
                </span>
                {' · '}Exact LTV {result.exactLtv !== null ? formatPercent(result.exactLtv) : 'n/a'}{' '}
                / LLTV {formatPercent(result.exactLltv)}
                {' · '}
                <ConfidenceBadge confidence={result.confidence} />
              </div>
            </div>
          </div>

          {/* ── P&L table ─────────────────────────────────────────────── */}
          <div className="preflight-pnl">
            <h3 className="preflight-section-label">Profit &amp; Cost Breakdown</h3>

            <div className="preflight-pnl__rows">
              <div className="preflight-pnl__row preflight-pnl__row--revenue">
                <span>Gross profit (seize estimate)</span>
                <strong>{formatWeth(result.grossProfitLoanAssets)}</strong>
              </div>

              <div className="preflight-pnl__row preflight-pnl__row--cost">
                <span>
                  Gas cost
                  <span className="preflight-pnl__sub">
                    {result.costs.estimatedGasUnits.toLocaleString()} gas units
                    {result.costs.gasPriceWei
                      ? ` · ${(Number(result.costs.gasPriceWei) / 1e9).toFixed(1)} gwei`
                      : ' · gas price unavailable'}
                  </span>
                </span>
                <span>{formatWeth(result.costs.gasCostLoanAssets)}</span>
              </div>

              <div className="preflight-pnl__row preflight-pnl__row--cost">
                <span>
                  Slippage (collateral → {loanSymbol} swap)
                  <span className="preflight-pnl__sub">{result.costs.slippageBps} bps</span>
                </span>
                <span>{formatWeth(result.costs.slippageCostLoanAssets)}</span>
              </div>

              <div className="preflight-pnl__row preflight-pnl__row--cost">
                <span>
                  Flash loan fee
                  <span className="preflight-pnl__sub">
                    Morpho — {result.costs.flashloanFeeBps} bps
                  </span>
                </span>
                <span>{formatWeth(result.costs.flashloanFeeLoanAssets)}</span>
              </div>

              <div className="preflight-pnl__row preflight-pnl__row--total">
                <span>Total costs</span>
                <span>{formatWeth(result.costs.totalCostLoanAssets)}</span>
              </div>

              <div
                className={`preflight-pnl__row preflight-pnl__row--net${
                  (result.netProfitLoanAssets ?? 0) > 0
                    ? ' preflight-pnl__row--net-positive'
                    : ' preflight-pnl__row--net-negative'
                }`}
              >
                <span>Net profit</span>
                <strong>{formatWeth(result.netProfitLoanAssets)}</strong>
              </div>

              {result.minProfitThresholdRaw !== '0' ? (
                <div
                  className={`preflight-pnl__row preflight-pnl__row--threshold${
                    result.meetsMinProfit ? '' : ' preflight-pnl__row--threshold-fail'
                  }`}
                >
                  <span>Min profit threshold</span>
                  <span>
                    {formatWeth(Number(result.minProfitThresholdRaw) / 1e18)} ·{' '}
                    {result.meetsMinProfit ? 'met ✓' : 'not met ✗'}
                  </span>
                </div>
              ) : null}
            </div>
          </div>

          {/* ── Risk flags ────────────────────────────────────────────── */}
          {blockingFlags.length > 0 || warningFlags.length > 0 ? (
            <div className="preflight-flags">
              <h3 className="preflight-section-label">Risk Flags</h3>

              <ul className="preflight-flag-list">
                {blockingFlags.map((flag) => (
                  <li key={flag} className="preflight-flag preflight-flag--blocking">
                    <span className="preflight-flag__dot" />
                    <span>{FLAG_LABELS[flag]}</span>
                    <span className="preflight-flag__tag">blocking</span>
                  </li>
                ))}
                {warningFlags.map((flag) => (
                  <li key={flag} className="preflight-flag preflight-flag--warning">
                    <span className="preflight-flag__dot" />
                    <span>{FLAG_LABELS[flag]}</span>
                    <span className="preflight-flag__tag">warning</span>
                  </li>
                ))}
              </ul>
            </div>
          ) : (
            <div className="preflight-flags">
              <h3 className="preflight-section-label">Risk Flags</h3>
              <div className="preflight-no-flags">No flags raised.</div>
            </div>
          )}

          {/* ── Operator line ─────────────────────────────────────────── */}
          <div className="preflight-operator-line">{result.operatorLine}</div>
        </div>
      ) : null}
    </section>
  );
}
