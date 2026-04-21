import { useCallback, useEffect, useMemo, useState } from 'react';
import type { ReactElement } from 'react';
import {
  aiExplainOpportunity,
  aiExplainPosition,
  checkPrivateMorphoExecution,
  confirmMorphoPosition,
  explainMarketPosition,
  explainOpportunity,
  findMorphoLiquidationCandidate,
  getAssistantStatus,
  getDashboardSummary,
  getOperatorWalletStatus,
  listLiveMarkets,
  listMarketPositions,
  listOpportunities,
  onLiquidationAlert,
  retryPrivateMorphoExecution,
  runPreflight,
  submitPrivateMorphoExecution,
} from './lib/desktop';
import type {
  AssistantStatus,
  DashboardSummary,
  LiquidationAlertPayload,
  MarketPositionSnapshot,
  MarketSnapshot,
  MorphoLiquidationCandidate,
  MorphoLiquidationCandidateSearchResult,
  MorphoPositionConfirmation,
  OperatorWalletStatus,
  PreflightResult,
  PrivateExecutionAttempt,
  Opportunity,
  OpportunityExplanation,
  PositionReviewExplanation,
} from './types/opportunity';
import { StatCard } from './components/StatCard';
import { OpportunityTable } from './components/OpportunityTable';
import { AIAnalystPanel } from './components/AIAnalystPanel';
import { MarketFeedPanel } from './components/MarketFeedPanel';
import { PositionFeedPanel } from './components/PositionFeedPanel';
import { PositionReviewPanel } from './components/PositionReviewPanel';
import { AiInsightsPanel } from './components/AiInsightsPanel';
import { PreflightPanel } from './components/PreflightPanel';
import { ReadyNowPanel } from './components/ReadyNowPanel';
import {
  describePhase4Route,
  isPhase4CompatibleConfirmation,
  isPhase4CompatibleMarket,
} from './lib/phase4';
import './styles.scss';

type ExplanationSource = 'live' | 'fallback';
type ViewTab = 'overview' | 'opportunities' | 'review';

function formatUsd(value: number): string {
  return new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    maximumFractionDigits: 2,
  }).format(value);
}

function errorMessage(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === 'string') return err;
  return 'Unknown error';
}

function formatPercent(value: number): string {
  return `${(value * 100).toFixed(2)}%`;
}

function shortAddress(value: string): string {
  return value.length <= 12 ? value : `${value.slice(0, 6)}…${value.slice(-4)}`;
}

function formatEth(value: number): string {
  const maximumFractionDigits = value >= 10 ? 3 : value >= 1 ? 4 : value >= 0.01 ? 5 : 6;

  return `${new Intl.NumberFormat('en-US', {
    minimumFractionDigits: 0,
    maximumFractionDigits,
  }).format(value)} ETH`;
}

export default function App(): ReactElement {
  const [assistantStatus, setAssistantStatus] = useState<AssistantStatus | null>(null);
  const [walletStatus, setWalletStatus] = useState<OperatorWalletStatus | null>(null);
  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [opportunities, setOpportunities] = useState<Opportunity[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [explanation, setExplanation] = useState<OpportunityExplanation | null>(null);
  const [explanationSource, setExplanationSource] = useState<ExplanationSource | null>(null);
  const [explanationNote, setExplanationNote] = useState<string | null>(null);

  const [liveMarkets, setLiveMarkets] = useState<MarketSnapshot[]>([]);
  const [selectedMarket, setSelectedMarket] = useState<MarketSnapshot | null>(null);

  const [marketPositions, setMarketPositions] = useState<MarketPositionSnapshot[]>([]);
  const [selectedPosition, setSelectedPosition] = useState<MarketPositionSnapshot | null>(null);
  const [positionExplanation, setPositionExplanation] = useState<PositionReviewExplanation | null>(
    null,
  );
  const [positionExplanationSource, setPositionExplanationSource] =
    useState<ExplanationSource | null>(null);
  const [positionExplanationNote, setPositionExplanationNote] = useState<string | null>(null);
  const [positionConfirmation, setPositionConfirmation] =
    useState<MorphoPositionConfirmation | null>(null);
  const [candidateSearch, setCandidateSearch] =
    useState<MorphoLiquidationCandidateSearchResult | null>(null);
  const [privateExecution, setPrivateExecution] = useState<PrivateExecutionAttempt | null>(null);
  const [activeTab, setActiveTab] = useState<ViewTab>('overview');
  const [focusBorrowerRowRequest, setFocusBorrowerRowRequest] = useState<{
    rowKey: string;
    nonce: number;
  } | null>(null);

  const [loadingDashboard, setLoadingDashboard] = useState(true);
  const [loadingExplanation, setLoadingExplanation] = useState(false);
  const [loadingMarkets, setLoadingMarkets] = useState(false);
  const [loadingPositions, setLoadingPositions] = useState(false);
  const [loadingPositionExplanation, setLoadingPositionExplanation] = useState(false);
  const [loadingPositionConfirmation, setLoadingPositionConfirmation] = useState(false);
  const [loadingCandidateSearch, setLoadingCandidateSearch] = useState(false);
  const [loadingPrivateExecution, setLoadingPrivateExecution] = useState(false);

  const [preflight, setPreflight] = useState<PreflightResult | null>(null);
  const [loadingPreflight, setLoadingPreflight] = useState(false);
  const [preflightError, setPreflightError] = useState<string | null>(null);

  // Live alert from background scanner — set when a liquidatable position is confirmed
  const [liveAlert, setLiveAlert] = useState<LiquidationAlertPayload | null>(null);

  const [error, setError] = useState<string | null>(null);
  const [marketError, setMarketError] = useState<string | null>(null);
  const [positionError, setPositionError] = useState<string | null>(null);
  const [confirmationError, setConfirmationError] = useState<string | null>(null);
  const [candidateSearchError, setCandidateSearchError] = useState<string | null>(null);
  const [privateExecutionError, setPrivateExecutionError] = useState<string | null>(null);

  const selectedOpportunity = useMemo(
    () => opportunities.find((item) => item.id === selectedId) ?? null,
    [opportunities, selectedId],
  );
  const phase4Markets = useMemo(
    () => liveMarkets.filter((market) => isPhase4CompatibleMarket(market)),
    [liveMarkets],
  );

  const loadDashboard = useCallback(async () => {
    setLoadingDashboard(true);
    setError(null);

    try {
      const [summaryData, opportunityData] = await Promise.all([
        getDashboardSummary(),
        listOpportunities(),
      ]);

      setSummary(summaryData);
      setOpportunities(opportunityData);

      setSelectedId((current) => {
        if (current && opportunityData.some((item) => item.id === current)) {
          return current;
        }

        return opportunityData[0]?.id ?? null;
      });
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoadingDashboard(false);
    }
  }, []);

  const loadAssistant = useCallback(async () => {
    try {
      const data = await getAssistantStatus();
      setAssistantStatus(data);
    } catch (err) {
      setError(errorMessage(err));
    }
  }, []);

  const loadWalletStatus = useCallback(async () => {
    try {
      const data = await getOperatorWalletStatus();
      setWalletStatus(data);
    } catch (err) {
      setError(errorMessage(err));
    }
  }, []);

  const loadMarkets = useCallback(async () => {
    setLoadingMarkets(true);
    setMarketError(null);

    try {
      const data = await listLiveMarkets();
      setLiveMarkets(data);

      setSelectedMarket((current) => {
        if (current) {
          const stillExists = data.find((item) => item.uniqueKey === current.uniqueKey);
          if (stillExists) {
            return stillExists;
          }
        }

        return data.find((item) => isPhase4CompatibleMarket(item)) ?? data[0] ?? null;
      });
    } catch (err) {
      setMarketError(errorMessage(err));
    } finally {
      setLoadingMarkets(false);
    }
  }, []);

  const loadPositions = useCallback(async (market: MarketSnapshot | null) => {
    if (!market) {
      setMarketPositions([]);
      setSelectedPosition(null);
      return;
    }

    setLoadingPositions(true);
    setPositionError(null);

    try {
      const data = await listMarketPositions(market.uniqueKey, market.lltv);
      setMarketPositions(data);

      setSelectedPosition((current) => {
        if (current) {
          const stillExists = data.find(
            (item) => item.userAddress.toLowerCase() === current.userAddress.toLowerCase(),
          );

          if (stillExists) {
            return stillExists;
          }
        }

        return data[0] ?? null;
      });
    } catch (err) {
      setPositionError(errorMessage(err));
    } finally {
      setLoadingPositions(false);
    }
  }, []);

  const refreshAll = useCallback(async () => {
    await Promise.all([loadDashboard(), loadMarkets(), loadAssistant(), loadWalletStatus()]);
  }, [loadAssistant, loadDashboard, loadMarkets, loadWalletStatus]);

  const loadOpportunityExplanation = useCallback(
    async (
      id: string,
    ): Promise<{
      data: OpportunityExplanation;
      source: ExplanationSource;
      note: string | null;
    }> => {
      if (assistantStatus?.enabled) {
        try {
          return {
            data: await aiExplainOpportunity(id),
            source: 'live',
            note: null,
          };
        } catch {
          return {
            data: await explainOpportunity(id),
            source: 'fallback',
            note: 'Live AI briefing was unavailable just now, so this card fell back to the local operator summary.',
          };
        }
      }

      return {
        data: await explainOpportunity(id),
        source: 'fallback',
        note: assistantStatus?.summary ?? 'Local fallback briefing active.',
      };
    },
    [assistantStatus],
  );

  const loadPositionExplanationSummary = useCallback(
    async (
      marketUniqueKey: string,
      marketLltv: number,
      userAddress: string,
    ): Promise<{
      data: PositionReviewExplanation;
      source: ExplanationSource;
      note: string | null;
    }> => {
      if (assistantStatus?.enabled) {
        try {
          return {
            data: await aiExplainPosition(marketUniqueKey, marketLltv, userAddress),
            source: 'live',
            note: null,
          };
        } catch {
          return {
            data: await explainMarketPosition(marketUniqueKey, marketLltv, userAddress),
            source: 'fallback',
            note: 'Live AI interpretation was unavailable just now, so this review is using the local fallback summary.',
          };
        }
      }

      return {
        data: await explainMarketPosition(marketUniqueKey, marketLltv, userAddress),
        source: 'fallback',
        note: assistantStatus?.summary ?? 'Local fallback briefing active.',
      };
    },
    [assistantStatus],
  );

  const applyCandidate = useCallback(
    (candidate: MorphoLiquidationCandidate, options?: { focusRow?: boolean }) => {
      const rowKey = `${candidate.position.marketUniqueKey}:${candidate.position.userAddress.toLowerCase()}`;

      setLiveMarkets((current) => {
        const exists = current.some((item) => item.uniqueKey === candidate.market.uniqueKey);
        if (exists) {
          return current.map((item) =>
            item.uniqueKey === candidate.market.uniqueKey ? candidate.market : item,
          );
        }

        return [candidate.market, ...current];
      });

      setMarketPositions((current) => {
        const sameMarket = current.some(
          (item) => item.marketUniqueKey === candidate.market.uniqueKey,
        );

        if (!sameMarket) return [candidate.position];

        const exists = current.some(
          (item) =>
            item.marketUniqueKey === candidate.position.marketUniqueKey &&
            item.userAddress.toLowerCase() === candidate.position.userAddress.toLowerCase(),
        );

        if (!exists) return [candidate.position, ...current];

        return current.map((item) =>
          item.marketUniqueKey === candidate.position.marketUniqueKey &&
          item.userAddress.toLowerCase() === candidate.position.userAddress.toLowerCase()
            ? candidate.position
            : item,
        );
      });

      setSelectedMarket(candidate.market);
      setSelectedPosition(candidate.position);
      setPositionExplanation(null);
      setPositionConfirmation(candidate.confirmation);
      setConfirmationError(null);
      setPrivateExecution(null);
      setPrivateExecutionError(null);
      setFocusBorrowerRowRequest(options?.focusRow ? { rowKey, nonce: Date.now() } : null);
      setActiveTab(options?.focusRow ? 'opportunities' : 'review');

      if (options?.focusRow) {
        window.setTimeout(() => {
          const borrowerBoard = document.getElementById('borrower-board');
          borrowerBoard?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        }, 0);
      }
    },
    [],
  );

  const findBorrower = useCallback(async () => {
    setLoadingCandidateSearch(true);
    setCandidateSearchError(null);

    try {
      const result = await findMorphoLiquidationCandidate();
      setCandidateSearch(result);

      const candidate = result.found ?? result.closest;
      if (candidate) {
        applyCandidate(candidate);
      }
    } catch (err) {
      setCandidateSearchError(errorMessage(err));
    } finally {
      setLoadingCandidateSearch(false);
    }
  }, [applyCandidate]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  // Subscribe to background-scanner live liquidation alerts
  useEffect(() => {
    let unlisten: (() => void) | null = null;

    void onLiquidationAlert((payload) => {
      setLiveAlert(payload);
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    void loadPositions(selectedMarket);
  }, [selectedMarket, loadPositions]);

  useEffect(() => {
    if (!selectedId) {
      setExplanation(null);
      setExplanationSource(null);
      setExplanationNote(null);
      return;
    }

    let cancelled = false;

    const run = async (): Promise<void> => {
      setLoadingExplanation(true);
      setExplanationNote(null);

      try {
        const result = await loadOpportunityExplanation(selectedId);

        if (!cancelled) {
          setExplanation(result.data);
          setExplanationSource(result.source);
          setExplanationNote(result.note);
        }
      } catch (err) {
        if (!cancelled) {
          setError(errorMessage(err));
        }
      } finally {
        if (!cancelled) {
          setLoadingExplanation(false);
        }
      }
    };

    void run();

    return () => {
      cancelled = true;
    };
  }, [assistantStatus, loadOpportunityExplanation, selectedId]);

  useEffect(() => {
    if (!selectedPosition || !selectedMarket) {
      setPositionExplanation(null);
      setPositionExplanationSource(null);
      setPositionExplanationNote(null);
      setPositionConfirmation(null);
      setConfirmationError(null);
      setLoadingPositionConfirmation(false);
      setPrivateExecution(null);
      setPrivateExecutionError(null);
      setPreflight(null);
      setPreflightError(null);
      return;
    }

    setPrivateExecution(null);
    setPrivateExecutionError(null);
    setPreflight(null);
    setPreflightError(null);

    let cancelled = false;

    const run = async (): Promise<void> => {
      setLoadingPositionExplanation(true);

      try {
        const [explanationData, confirmationResult] = await Promise.allSettled([
          loadPositionExplanationSummary(
            selectedMarket.uniqueKey,
            selectedMarket.lltv,
            selectedPosition.userAddress,
          ),
          confirmMorphoPosition(selectedMarket.uniqueKey, selectedPosition.userAddress),
        ]);

        if (!cancelled) {
          if (explanationData.status === 'fulfilled') {
            setPositionExplanation(explanationData.value.data);
            setPositionExplanationSource(explanationData.value.source);
            setPositionExplanationNote(explanationData.value.note);
          } else {
            setPositionError(errorMessage(explanationData.reason));
          }

          if (confirmationResult.status === 'fulfilled') {
            setPositionConfirmation(confirmationResult.value);
            setConfirmationError(null);
          } else {
            setPositionConfirmation(null);
            setConfirmationError(errorMessage(confirmationResult.reason));
          }
        }
      } catch (err) {
        if (!cancelled) {
          setPositionError(errorMessage(err));
        }
      } finally {
        if (!cancelled) {
          setLoadingPositionExplanation(false);
          setLoadingPositionConfirmation(false);
        }
      }
    };

    setConfirmationError(null);
    setLoadingPositionConfirmation(true);
    void run();

    return () => {
      cancelled = true;
    };
  }, [loadPositionExplanationSummary, selectedPosition, selectedMarket]);

  const submitPrivateExecution = useCallback(async () => {
    if (!selectedMarket || !selectedPosition) return;

    setLoadingPrivateExecution(true);
    setPrivateExecutionError(null);

    try {
      const result = await submitPrivateMorphoExecution(
        selectedMarket.uniqueKey,
        selectedPosition.userAddress,
      );
      setPrivateExecution(result);
    } catch (err) {
      setPrivateExecutionError(errorMessage(err));
    } finally {
      setLoadingPrivateExecution(false);
    }
  }, [selectedMarket, selectedPosition]);

  const retryPrivateExecution = useCallback(async () => {
    if (!selectedMarket || !selectedPosition || !privateExecution) return;

    setLoadingPrivateExecution(true);
    setPrivateExecutionError(null);

    try {
      const result = await retryPrivateMorphoExecution(
        selectedMarket.uniqueKey,
        selectedPosition.userAddress,
        privateExecution.attemptNumber,
        privateExecution.txHash,
      );
      setPrivateExecution(result);
    } catch (err) {
      setPrivateExecutionError(errorMessage(err));
    } finally {
      setLoadingPrivateExecution(false);
    }
  }, [selectedMarket, selectedPosition, privateExecution]);

  const executePreflight = useCallback(async () => {
    if (!selectedMarket || !selectedPosition) return;
    setLoadingPreflight(true);
    setPreflightError(null);
    try {
      const result = await runPreflight(selectedMarket.uniqueKey, selectedPosition.userAddress);
      setPreflight(result);
    } catch (err) {
      setPreflightError(errorMessage(err));
    } finally {
      setLoadingPreflight(false);
    }
  }, [selectedMarket, selectedPosition]);

  // Auto-run preflight whenever the user lands on the Execute tab with a position loaded
  useEffect(() => {
    if (
      activeTab !== 'review' ||
      !selectedPosition ||
      !selectedMarket ||
      preflight !== null ||
      loadingPreflight
    )
      return;
    void executePreflight();
  }, [activeTab, executePreflight, loadingPreflight, preflight, selectedMarket, selectedPosition]);

  useEffect(() => {
    if (
      !privateExecution?.txHash ||
      !privateExecution.maxBlockNumber ||
      !['submitted', 'pending'].includes(privateExecution.status)
    ) {
      return;
    }

    let cancelled = false;

    const interval = window.setInterval(() => {
      void (async () => {
        try {
          const next = await checkPrivateMorphoExecution(
            privateExecution.txHash as string,
            privateExecution.maxBlockNumber as number,
          );

          if (!cancelled) {
            setPrivateExecution((current) =>
              current
                ? {
                    ...current,
                    status: next.status,
                    currentBlockNumber: next.currentBlockNumber,
                    summary: next.summary,
                    error: next.error,
                    gasLimitRaw: current.gasLimitRaw ?? next.gasLimitRaw,
                  }
                : next,
            );
          }
        } catch (err) {
          if (!cancelled) {
            setPrivateExecutionError(errorMessage(err));
          }
        }
      })();
    }, 3000);

    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, [privateExecution]);

  const highlightedCandidate = candidateSearch?.found ?? candidateSearch?.closest ?? null;
  const selectedRouteSupported = isPhase4CompatibleConfirmation(positionConfirmation);
  const operatorFocusTitle = selectedPosition
    ? `${selectedMarket?.market ?? selectedPosition.marketLabel} · ${shortAddress(selectedPosition.userAddress)}`
    : 'No borrower selected';
  const operatorFocusSummary = !selectedPosition
    ? 'Pick a borrower row or use Find Borrower to anchor the review panels.'
    : positionConfirmation
      ? positionConfirmation.liquidationLiveThisBlock
        ? 'Live on the current block. This is the moment where private submission matters.'
        : selectedRouteSupported
          ? `Not live yet. Exact LTV is ${positionConfirmation.exactLtv === null ? 'n/a' : formatPercent(positionConfirmation.exactLtv)} against LLTV ${formatPercent(positionConfirmation.exactLltv)}.`
          : 'This borrower is outside the current Phase 4 route lock.'
      : selectedPosition.statusReason;

  return (
    <main className="app-shell">
      <header className="topbar">
        <div>
          <p className="eyebrow">Operator Console</p>
          <h1>Liquidation Ops</h1>
          <p className="subtle">Rust-backed Tauri desktop shell for Morpho liquidation review.</p>
          {assistantStatus ? (
            <div className="topbar-meta">
              <div className="topbar-meta__group">
                <span
                  className={`assistant-chip${assistantStatus.enabled ? ' assistant-chip--live' : ''}`}
                >
                  {assistantStatus.enabled
                    ? `AI live${assistantStatus.model ? ` · ${assistantStatus.model}` : ''}`
                    : 'AI fallback'}
                </span>
                <span className="topbar-meta__text">{assistantStatus.summary}</span>
              </div>

              {walletStatus ? (
                <div className="topbar-meta__group">
                  <span className="assistant-chip assistant-chip--wallet">
                    {walletStatus.address
                      ? `Operator ${shortAddress(walletStatus.address)}`
                      : 'Operator wallet'}
                  </span>
                  <span className="topbar-meta__text topbar-meta__text--strong">
                    {walletStatus.balanceEth === null
                      ? 'Balance unavailable'
                      : formatEth(walletStatus.balanceEth)}
                  </span>
                  {walletStatus.executorAddress ? (
                    <span className="topbar-meta__text">
                      Executor {shortAddress(walletStatus.executorAddress)}
                    </span>
                  ) : null}
                  <span className="topbar-meta__text">{walletStatus.summary}</span>
                </div>
              ) : null}
            </div>
          ) : null}
        </div>

        <div className="topbar-actions">
          <button className="refresh-button" onClick={() => void refreshAll()}>
            Refresh Snapshot
          </button>
          <button
            className="refresh-button refresh-button--accent"
            onClick={() => void findBorrower()}
            disabled={loadingCandidateSearch}
          >
            {loadingCandidateSearch ? 'Searching…' : 'Find Borrower'}
          </button>
        </div>
      </header>

      {error ? <div className="error-banner">{error}</div> : null}
      {candidateSearchError ? <div className="error-banner">{candidateSearchError}</div> : null}

      {liveAlert ? (
        <div className="liquidation-alert-banner">
          <div className="liquidation-alert-banner__left">
            <span className="liquidation-alert-banner__badge">LIVE</span>
            <span className="liquidation-alert-banner__text">
              {liveAlert.marketLabel} — {shortAddress(liveAlert.borrower)}
              {liveAlert.grossProfitLoanAssets !== null
                ? ` — est. gross profit ${liveAlert.grossProfitLoanAssets.toFixed(4)} ${liveAlert.loanAssetSymbol ?? 'WETH'}`
                : ''}{' '}
              · borrow {formatUsd(liveAlert.borrowUsd)} · scanned {liveAlert.scannedMarkets}{' '}
              markets, {liveAlert.confirmedPositions} confirmed
            </span>
          </div>
          <div className="liquidation-alert-banner__actions">
            <button
              className="refresh-button refresh-button--accent"
              onClick={() => {
                void findBorrower();
                setActiveTab('review');
                setLiveAlert(null);
              }}
            >
              Execute Now
            </button>
            <button className="filter-toggle" onClick={() => setLiveAlert(null)}>
              Dismiss
            </button>
          </div>
        </div>
      ) : null}

      {candidateSearch ? (
        <section
          className={
            candidateSearch.found
              ? 'candidate-search-banner candidate-search-banner--found'
              : 'candidate-search-banner'
          }
        >
          <div>
            <strong>
              {candidateSearch.found
                ? 'Live borrower found'
                : highlightedCandidate
                  ? 'Closest borrower selected'
                  : 'Search complete'}
            </strong>
            <p>{candidateSearch.summary}</p>
            {candidateSearch.errors.length > 0 ? (
              <p className="candidate-search-banner__meta">
                {candidateSearch.errors.length} market or confirmation errors skipped.
              </p>
            ) : null}
          </div>

          {highlightedCandidate ? (
            <button
              className="filter-toggle"
              onClick={() => applyCandidate(highlightedCandidate, { focusRow: true })}
            >
              Select Row
            </button>
          ) : null}
        </section>
      ) : null}

      <nav className="view-tabs" aria-label="Primary views">
        {(
          [
            ['overview', 'Dashboard'],
            ['opportunities', 'Markets'],
            ['review', 'Execute'],
          ] as const
        ).map(([tab, label]) => (
          <button
            key={tab}
            className={`view-tab${activeTab === tab ? ' view-tab--active' : ''}`}
            onClick={() => setActiveTab(tab)}
          >
            {label}
          </button>
        ))}
      </nav>

      {activeTab === 'overview' || activeTab === 'review' ? (
        <section
          className={`operator-focus${activeTab === 'review' ? ' operator-focus--compact' : ''}`}
        >
          <div className="operator-focus__main">
            <p className="operator-focus__eyebrow">
              {activeTab === 'review' ? 'Execute Focus' : 'Operator Focus'}
            </p>
            <h2>{operatorFocusTitle}</h2>
            <p>{operatorFocusSummary}</p>
          </div>

          {activeTab === 'overview' ? (
            <div className="operator-focus__stats">
              <div className="operator-focus__stat">
                <span>Market</span>
                <strong>{selectedMarket?.market ?? '—'}</strong>
              </div>
              <div className="operator-focus__stat">
                <span>Route</span>
                <strong>{selectedMarket ? describePhase4Route(selectedMarket) : '—'}</strong>
              </div>
              <div className="operator-focus__stat">
                <span>Gap</span>
                <strong>
                  {selectedPosition
                    ? `${selectedPosition.distanceToLltv >= 0 ? '+' : ''}${(selectedPosition.distanceToLltv * 100).toFixed(2)} pts`
                    : '—'}
                </strong>
              </div>
              <div className="operator-focus__stat">
                <span>On-chain</span>
                <strong>
                  {positionConfirmation
                    ? positionConfirmation.liquidationLiveThisBlock
                      ? 'live now'
                      : 'not live'
                    : 'awaiting'}
                </strong>
              </div>
              <div className="operator-focus__stat">
                <span>Phase 4</span>
                <strong>
                  {selectedPosition ? (selectedRouteSupported ? 'supported' : 'unsupported') : '—'}
                </strong>
              </div>
            </div>
          ) : null}
        </section>
      ) : null}

      {activeTab === 'overview' ? (
        <>
          <ReadyNowPanel
            opportunities={opportunities}
            candidateSearch={candidateSearch}
            positionConfirmation={positionConfirmation}
            selectedRouteSupported={selectedRouteSupported}
            privateExecution={privateExecution}
            preflight={preflight}
            loadingCandidateSearch={loadingCandidateSearch}
            onFindBorrower={() => void findBorrower()}
            onSelectCandidate={(candidate) => applyCandidate(candidate)}
            onGoToReview={() => setActiveTab('review')}
          />

          <section className="stats-grid">
            <StatCard
              label="Protocol"
              value={summary?.protocol ?? (loadingDashboard ? 'Loading…' : '—')}
            />
            <StatCard
              label="Chain"
              value={summary?.chain ?? (loadingDashboard ? 'Loading…' : '—')}
            />
            <StatCard
              label="Scan Status"
              value={summary?.scanStatus ?? (loadingDashboard ? 'Loading…' : '—')}
            />
            <StatCard
              label="Relay Status"
              value={summary?.relayStatus ?? (loadingDashboard ? 'Loading…' : '—')}
              accent="warn"
            />
            <StatCard
              label="Candidates"
              value={summary ? String(summary.candidateCount) : loadingDashboard ? '…' : '0'}
            />
            <StatCard
              label="Actionable"
              value={summary ? String(summary.actionableCount) : loadingDashboard ? '…' : '0'}
              accent="good"
            />
            <StatCard
              label="Borrow USD on Board"
              value={
                summary ? formatUsd(summary.totalBorrowUsd) : loadingDashboard ? 'Loading…' : '—'
              }
              accent="good"
            />
          </section>

          <section className="content-grid">
            <OpportunityTable
              rows={opportunities}
              selectedId={selectedId}
              onSelect={setSelectedId}
            />

            <AIAnalystPanel
              assistantStatus={assistantStatus}
              opportunity={selectedOpportunity}
              explanation={explanation}
              source={explanationSource}
              note={explanationNote}
              loading={loadingExplanation}
            />
          </section>
        </>
      ) : null}

      {activeTab === 'opportunities' ? (
        <>
          <MarketFeedPanel
            rows={liveMarkets}
            loading={loadingMarkets}
            error={marketError}
            selectedKey={selectedMarket?.uniqueKey ?? null}
            onSelect={setSelectedMarket}
          />

          <section className="content-grid">
            <PositionFeedPanel
              marketLabel={
                selectedMarket
                  ? `${selectedMarket.market}${
                      isPhase4CompatibleMarket(selectedMarket)
                        ? ''
                        : ' — outside Phase 4 route lock'
                    }`
                  : null
              }
              rows={marketPositions}
              loading={loadingPositions}
              error={positionError}
              selectedUserAddress={selectedPosition?.userAddress ?? null}
              focusRowRequest={focusBorrowerRowRequest}
              onSelect={setSelectedPosition}
            />
          </section>
        </>
      ) : null}

      {activeTab === 'review' ? (
        <>
          <PreflightPanel
            position={selectedPosition}
            result={preflight}
            loading={loadingPreflight}
            error={preflightError}
            onRun={() => void executePreflight()}
          />

          <section className="content-grid">
            <PositionReviewPanel
              assistantStatus={assistantStatus}
              position={selectedPosition}
              explanation={positionExplanation}
              explanationSource={positionExplanationSource}
              explanationNote={positionExplanationNote}
              loading={loadingPositionExplanation}
              confirmation={positionConfirmation}
              confirmationLoading={loadingPositionConfirmation}
              confirmationError={confirmationError}
              privateExecution={privateExecution}
              privateExecutionLoading={loadingPrivateExecution}
              privateExecutionError={privateExecutionError}
              onSubmitPrivateExecution={() => void submitPrivateExecution()}
              onRetryPrivateExecution={() => void retryPrivateExecution()}
            />

            <AiInsightsPanel
              assistantStatus={assistantStatus}
              selectedMarket={
                isPhase4CompatibleMarket(selectedMarket)
                  ? selectedMarket
                  : (phase4Markets[0] ?? selectedMarket)
              }
            />
          </section>
        </>
      ) : null}
    </main>
  );
}
