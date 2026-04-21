import type { ReactElement } from 'react';
import type {
  MorphoLiquidationCandidate,
  MorphoLiquidationCandidateSearchResult,
  MorphoPositionConfirmation,
  Opportunity,
  PreflightResult,
  PrivateExecutionAttempt,
} from '../types/opportunity';

type ReadyNowPanelProps = {
  opportunities: Opportunity[];
  candidateSearch: MorphoLiquidationCandidateSearchResult | null;
  positionConfirmation: MorphoPositionConfirmation | null;
  selectedRouteSupported: boolean;
  privateExecution: PrivateExecutionAttempt | null;
  preflight: PreflightResult | null;
  loadingCandidateSearch: boolean;
  onFindBorrower: () => void;
  onSelectCandidate: (candidate: MorphoLiquidationCandidate) => void;
  onGoToReview: () => void;
};

type StepStatus = 'pending' | 'active' | 'done' | 'live';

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

function shortAddress(value: string): string {
  return value.length <= 12 ? value : `${value.slice(0, 6)}…${value.slice(-4)}`;
}

function formatGap(value: number): string {
  const sign = value < 0 ? '' : '+';
  return `${sign}${(value * 100).toFixed(2)} pts`;
}

function stepClass(status: StepStatus): string {
  return `ready-step ready-step--${status}`;
}

export function ReadyNowPanel({
  opportunities,
  candidateSearch,
  positionConfirmation,
  selectedRouteSupported,
  privateExecution,
  preflight,
  loadingCandidateSearch,
  onFindBorrower,
  onSelectCandidate,
  onGoToReview,
}: ReadyNowPanelProps): ReactElement {
  const found = candidateSearch?.found ?? null;
  const closest = candidateSearch?.closest ?? null;

  // Derive hot items — confirmed live candidate first, then actionable opportunities
  const actionableOpportunities = opportunities.filter((o) => o.status === 'actionable');

  // Step states
  const step1Done = candidateSearch !== null;
  const step2Done = positionConfirmation !== null;
  const step3Done =
    step2Done && selectedRouteSupported && positionConfirmation?.liquidatable === true;
  const step4Done = preflight !== null;
  const step5Done = privateExecution !== null;
  const step6Status = !step5Done
    ? 'pending'
    : privateExecution?.status === 'landed'
      ? 'done'
      : ['submitted', 'pending'].includes(privateExecution?.status ?? '')
        ? 'live'
        : 'active';

  function stepStatus(n: number): StepStatus {
    if (n === 1) {
      if (step1Done) return 'done';
      return loadingCandidateSearch ? 'live' : 'active';
    }
    if (n === 2) {
      if (!step1Done) return 'pending';
      if (step2Done) return 'done';
      return 'active';
    }
    if (n === 3) {
      if (!step2Done) return 'pending';
      if (step3Done) return 'done';
      if (positionConfirmation?.liquidationLiveThisBlock) return 'live';
      return 'active';
    }
    if (n === 4) {
      if (!step3Done) return 'pending';
      if (step4Done) return preflight?.shouldExecute ? 'done' : 'active';
      return 'active';
    }
    if (n === 5) {
      if (!step4Done) return 'pending';
      if (step5Done) return 'done';
      return preflight?.shouldExecute ? 'active' : 'pending';
    }
    if (n === 6) {
      if (!step5Done) return 'pending';
      return step6Status;
    }
    return 'pending';
  }

  const isLiveNow = found?.confirmation.liquidationLiveThisBlock ?? false;

  return (
    <section className="ready-now-panel">
      <div className="ready-now-panel__header">
        <div>
          <p className="eyebrow">Ready Now</p>
          <h2>Tonight's Liquidation Guide</h2>
          <p className="ready-now-panel__sub">
            {isLiveNow && preflight?.shouldExecute
              ? `GO — est. net profit ${preflight.netProfitLoanAssets !== null ? preflight.netProfitLoanAssets.toFixed(4) : '?'} ${preflight.loanAssetSymbol}. Submit via Execute tab now.`
              : isLiveNow
                ? 'Live borrower confirmed on-chain. Run preflight on the Execute tab, then submit.'
                : found
                  ? 'Borrower found — open the Execute tab to run preflight and submit.'
                  : actionableOpportunities.length > 0
                    ? `${actionableOpportunities.length} actionable position${actionableOpportunities.length > 1 ? 's' : ''} in indexed data.`
                    : 'Scan markets to find a liquidatable borrower.'}
          </p>
        </div>

        <button
          className="refresh-button refresh-button--accent"
          onClick={onFindBorrower}
          disabled={loadingCandidateSearch}
        >
          {loadingCandidateSearch ? 'Scanning…' : 'Find Borrower'}
        </button>
      </div>

      <div className="ready-now-panel__body">
        {/* ── Hot items ──────────────────────────────────────── */}
        <div className="ready-now-panel__col ready-now-panel__col--targets">
          <h3 className="ready-now-panel__col-label">Active Targets</h3>

          {!found && !closest && actionableOpportunities.length === 0 ? (
            <div className="ready-now-empty">
              No confirmed targets yet. Hit <strong>Find Borrower</strong> to scan Phase 4 markets.
            </div>
          ) : null}

          {found ? (
            <button
              className={`ready-target ready-target--${found.confirmation.liquidationLiveThisBlock ? 'live' : 'hot'}`}
              onClick={() => onSelectCandidate(found)}
            >
              <div className="ready-target__badge">
                {found.confirmation.liquidationLiveThisBlock ? 'LIVE' : 'Confirmed'}
              </div>
              <div className="ready-target__market">{found.market.market}</div>
              <div className="ready-target__borrower">
                {shortAddress(found.position.userAddress)}
              </div>
              <div className="ready-target__meta">
                <span>{formatUsd(found.position.borrowAssetsUsd)}</span>
                <span className="ready-target__gap">
                  {formatGap(found.position.distanceToLltv)}
                </span>
              </div>
              {preflight !== null ? (
                <div
                  className={`ready-target__profit${preflight.shouldExecute ? ' ready-target__profit--go' : ''}`}
                >
                  {preflight.shouldExecute
                    ? 'GO'
                    : preflight.confidence === 'blocked'
                      ? 'BLOCKED'
                      : 'HOLD'}
                  {' — net '}
                  <strong>
                    {preflight.netProfitLoanAssets !== null
                      ? `${preflight.netProfitLoanAssets.toFixed(4)} ${preflight.loanAssetSymbol}`
                      : 'calculating…'}
                  </strong>
                </div>
              ) : found.confirmation.preliminarySeizeProfit.grossProfitLoanAssets !== null ? (
                <div className="ready-target__profit">
                  Gross est.:{' '}
                  <strong>
                    {found.confirmation.preliminarySeizeProfit.grossProfitLoanAssets.toFixed(4)}{' '}
                    {found.confirmation.loanAsset.symbol ?? ''}
                  </strong>
                </div>
              ) : null}
              <div className="ready-target__action">→ Open in Execute</div>
            </button>
          ) : null}

          {closest && closest !== found ? (
            <button
              className="ready-target ready-target--close"
              onClick={() => onSelectCandidate(closest)}
            >
              <div className="ready-target__badge">Closest</div>
              <div className="ready-target__market">{closest.market.market}</div>
              <div className="ready-target__borrower">
                {shortAddress(closest.position.userAddress)}
              </div>
              <div className="ready-target__meta">
                <span>{formatUsd(closest.position.borrowAssetsUsd)}</span>
                <span className="ready-target__gap">
                  {formatGap(closest.position.distanceToLltv)}
                </span>
              </div>
              <div className="ready-target__action">→ Open in Execute</div>
            </button>
          ) : null}

          {actionableOpportunities.slice(0, 4).map((opp) => (
            <div key={opp.id} className="ready-opp-row">
              <div className="ready-opp-row__left">
                <span className="ready-opp-row__market">{opp.market}</span>
                <span className="ready-opp-row__borrower">{shortAddress(opp.borrower)}</span>
              </div>
              <div className="ready-opp-row__right">
                <span>{formatUsd(opp.borrowUsd)}</span>
                <span className="ready-opp-row__ltv">LTV {formatPercent(opp.ltvProxy)}</span>
                <span className="ready-opp-row__gap">{formatGap(opp.distanceToLltv)}</span>
              </div>
            </div>
          ))}

          {positionConfirmation ? (
            <div
              className={`ready-confirmation-line${positionConfirmation.liquidationLiveThisBlock ? ' ready-confirmation-line--live' : ''}`}
            >
              <span>
                {positionConfirmation.liquidationLiveThisBlock
                  ? 'On-chain: LIQUIDATABLE this block'
                  : `On-chain: not live · exact LTV ${positionConfirmation.exactLtv !== null ? formatPercent(positionConfirmation.exactLtv) : 'n/a'} / LLTV ${formatPercent(positionConfirmation.exactLltv)}`}
              </span>
              <button className="filter-toggle" onClick={onGoToReview}>
                {positionConfirmation.liquidationLiveThisBlock
                  ? 'Execute Now →'
                  : 'Go to Execute →'}
              </button>
            </div>
          ) : null}
        </div>

        {/* ── Playbook ──────────────────────────────────────── */}
        <div className="ready-now-panel__col ready-now-panel__col--playbook">
          <h3 className="ready-now-panel__col-label">Execution Playbook</h3>

          <ol className="ready-steps">
            <li className={stepClass(stepStatus(1))}>
              <span className="ready-step__num">1</span>
              <div className="ready-step__body">
                <strong>Find Borrower</strong>
                <p>
                  Hit <em>Find Borrower</em> to scan all Phase 4 compatible markets (WETH debt /
                  wstETH, weETH or rETH collateral) and locate the position closest to or past LLTV.
                </p>
                {candidateSearch && (
                  <span className="ready-step__note">
                    Scanned {candidateSearch.scannedMarkets} markets,{' '}
                    {candidateSearch.confirmedPositions} confirmed.
                  </span>
                )}
              </div>
            </li>

            <li className={stepClass(stepStatus(2))}>
              <span className="ready-step__num">2</span>
              <div className="ready-step__body">
                <strong>On-chain Confirmation</strong>
                <p>
                  The Execute tab fetches a live RPC snapshot: exact LTV, debt &amp; collateral
                  amounts, oracle price, and whether the position is liquidatable this block.
                </p>
                {positionConfirmation && (
                  <span className="ready-step__note">
                    Block #{positionConfirmation.blockNumber} ·{' '}
                    {positionConfirmation.liquidationLiveThisBlock ? (
                      <span className="ready-step__live">liquidatable now</span>
                    ) : (
                      'not yet liquidatable'
                    )}
                  </span>
                )}
              </div>
            </li>

            <li className={stepClass(stepStatus(3))}>
              <span className="ready-step__num">3</span>
              <div className="ready-step__body">
                <strong>Route &amp; Eligibility Check</strong>
                <p>
                  Verify the Phase 4 route is supported (WETH debt with compatible collateral) and
                  the position has crossed LLTV this block.
                </p>
                {positionConfirmation && (
                  <span className="ready-step__note">
                    Route: {selectedRouteSupported ? 'supported' : 'unsupported'} ·{' '}
                    {positionConfirmation.preliminarySeizeProfit.grossProfitLoanAssets !== null
                      ? `~${positionConfirmation.preliminarySeizeProfit.grossProfitLoanAssets.toFixed(4)} ${positionConfirmation.loanAsset.symbol ?? ''} gross`
                      : 'profit n/a'}
                  </span>
                )}
              </div>
            </li>

            <li className={stepClass(stepStatus(4))}>
              <span className="ready-step__num">4</span>
              <div className="ready-step__body">
                <strong>Preflight Check — GO / HOLD</strong>
                <p>
                  The Execute tab auto-runs a full cost model: live gas price, slippage, flash-loan
                  fee, and net profit vs. your minimum threshold. Result is a GO or HOLD decision.
                </p>
                {preflight ? (
                  <span
                    className={`ready-step__note${preflight.shouldExecute ? ' ready-step__live' : ''}`}
                  >
                    {preflight.shouldExecute
                      ? 'GO'
                      : preflight.confidence === 'blocked'
                        ? 'BLOCKED'
                        : 'HOLD'}{' '}
                    — net{' '}
                    {preflight.netProfitLoanAssets !== null
                      ? `${preflight.netProfitLoanAssets.toFixed(4)} ${preflight.loanAssetSymbol}`
                      : 'calculating…'}
                    {preflight.blockingFlags.length > 0
                      ? ` · ${preflight.blockingFlags.length} blocking flag${preflight.blockingFlags.length > 1 ? 's' : ''}`
                      : ''}
                  </span>
                ) : null}
              </div>
            </li>

            <li className={stepClass(stepStatus(5))}>
              <span className="ready-step__num">5</span>
              <div className="ready-step__body">
                <strong>Submit Private Execution</strong>
                <p>
                  When preflight returns GO, click <em>Submit Private Execution</em> on the Execute
                  tab. The transaction is bundled and relayed via Flashbots to avoid front-running.
                </p>
                {privateExecution && (
                  <span className="ready-step__note">
                    Attempt #{privateExecution.attemptNumber} · status:{' '}
                    <strong>{privateExecution.status}</strong>
                  </span>
                )}
              </div>
            </li>

            <li className={stepClass(stepStatus(6))}>
              <span className="ready-step__num">6</span>
              <div className="ready-step__body">
                <strong>Monitor &amp; Confirm Landing</strong>
                <p>
                  The app polls for bundle inclusion every 3 s. Status transitions: submitted →
                  pending → landed (profit secured) or expired/reverted (retry). Once landed, the
                  collateral seize is confirmed on-chain and you keep the net profit.
                </p>
                {privateExecution?.status === 'landed' && (
                  <span className="ready-step__note ready-step__live">
                    Landed — liquidation complete. Profit secured.
                  </span>
                )}
                {privateExecution?.status === 'expired' && (
                  <span className="ready-step__note">
                    Expired — use <em>Retry</em> on the Execute tab.
                  </span>
                )}
              </div>
            </li>
          </ol>
        </div>
      </div>
    </section>
  );
}
