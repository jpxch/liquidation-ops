import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  explainMarketPosition,
  explainOpportunity,
  getDashboardSummary,
  listLiveMarkets,
  listMarketPositions,
  listOpportunities,
} from './lib/desktop';
import type {
  DashboardSummary,
  MarketPositionSnapshot,
  MarketSnapshot,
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
import './styles.scss';

function formatUsd(value: number): string {
  return new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    maximumFractionDigits: 2,
  }).format(value);
}

export default function App(): JSX.Element {
  const [summary, setSummary] = useState<DashboardSummary | null>(null);
  const [opportunities, setOpportunities] = useState<Opportunity[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [explanation, setExplanation] = useState<OpportunityExplanation | null>(null);

  const [liveMarkets, setLiveMarkets] = useState<MarketSnapshot[]>([]);
  const [selectedMarket, setSelectedMarket] = useState<MarketSnapshot | null>(null);

  const [marketPositions, setMarketPositions] = useState<MarketPositionSnapshot[]>([]);
  const [selectedPosition, setSelectedPosition] = useState<MarketPositionSnapshot | null>(null);
  const [positionExplanation, setPositionExplanation] = useState<PositionReviewExplanation | null>(
    null,
  );

  const [loadingDashboard, setLoadingDashboard] = useState(true);
  const [loadingExplanation, setLoadingExplanation] = useState(false);
  const [loadingMarkets, setLoadingMarkets] = useState(false);
  const [loadingPositions, setLoadingPositions] = useState(false);
  const [loadingPositionExplanation, setLoadingPositionExplanation] = useState(false);

  const [error, setError] = useState<string | null>(null);
  const [marketError, setMarketError] = useState<string | null>(null);
  const [positionError, setPositionError] = useState<string | null>(null);

  const selectedOpportunity = useMemo(
    () => opportunities.find((item) => item.id === selectedId) ?? null,
    [opportunities, selectedId],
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
      setError(err instanceof Error ? err.message : 'Unknown error');
    } finally {
      setLoadingDashboard(false);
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

        return data[0] ?? null;
      });
    } catch (err) {
      setMarketError(err instanceof Error ? err.message : 'Unknown error');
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
      setPositionError(err instanceof Error ? err.message : 'Unknown error');
    } finally {
      setLoadingPositions(false);
    }
  }, []);

  const refreshAll = useCallback(async () => {
    await Promise.all([loadDashboard(), loadMarkets()]);
  }, [loadDashboard, loadMarkets]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  useEffect(() => {
    void loadPositions(selectedMarket);
  }, [selectedMarket, loadPositions]);

  useEffect(() => {
    if (!selectedId) {
      setExplanation(null);
      return;
    }

    let cancelled = false;

    const run = async (): Promise<void> => {
      setLoadingExplanation(true);

      try {
        const data = await explainOpportunity(selectedId);

        if (!cancelled) {
          setExplanation(data);
        }
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : 'Unknown error');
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
  }, [selectedId]);

  useEffect(() => {
    if (!selectedPosition || !selectedMarket) {
      setPositionExplanation(null);
      return;
    }

    let cancelled = false;

    const run = async (): Promise<void> => {
      setLoadingPositionExplanation(true);

      try {
        const data = await explainMarketPosition(
          selectedMarket.uniqueKey,
          selectedMarket.lltv,
          selectedPosition.userAddress,
        );

        if (!cancelled) {
          setPositionExplanation(data);
        }
      } catch (err) {
        if (!cancelled) {
          setPositionError(err instanceof Error ? err.message : 'Unknown error');
        }
      } finally {
        if (!cancelled) {
          setLoadingPositionExplanation(false);
        }
      }
    };

    void run();

    return () => {
      cancelled = true;
    };
  }, [selectedPosition, selectedMarket]);

  return (
    <main className="app-shell">
      <header className="topbar">
        <div>
          <p className="eyebrow">Operator Console</p>
          <h1>Liquidation Ops</h1>
          <p className="subtle">Rust-backed Tauri desktop shell for Morpho liquidation review.</p>
        </div>

        <button className="refresh-button" onClick={() => void refreshAll()}>
          Refresh Snapshot
        </button>
      </header>

      {error ? <div className="error-banner">{error}</div> : null}

      <section className="stats-grid">
        <StatCard
          label="Protocol"
          value={summary?.protocol ?? (loadingDashboard ? 'Loading…' : '—')}
        />
        <StatCard label="Chain" value={summary?.chain ?? (loadingDashboard ? 'Loading…' : '—')} />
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
          label="Total Est. Net"
          value={
            summary ? formatUsd(summary.totalEstimatedNetUsd) : loadingDashboard ? 'Loading…' : '—'
          }
          accent="good"
        />
      </section>

      <section className="content-grid">
        <OpportunityTable rows={opportunities} selectedId={selectedId} onSelect={setSelectedId} />

        <AIAnalystPanel
          opportunity={selectedOpportunity}
          explanation={explanation}
          loading={loadingExplanation}
        />
      </section>

      <MarketFeedPanel
        rows={liveMarkets}
        loading={loadingMarkets}
        error={marketError}
        selectedKey={selectedMarket?.uniqueKey ?? null}
        onSelect={setSelectedMarket}
      />

      <section className="content-grid">
        <PositionFeedPanel
          marketLabel={selectedMarket?.market ?? null}
          rows={marketPositions}
          loading={loadingPositions}
          error={positionError}
          selectedUserAddress={selectedPosition?.userAddress ?? null}
          onSelect={setSelectedPosition}
        />

        <PositionReviewPanel
          position={selectedPosition}
          explanation={positionExplanation}
          loading={loadingPositionExplanation}
        />
      </section>
    </main>
  );
}
