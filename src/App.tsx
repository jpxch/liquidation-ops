import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  explainOpportunity,
  getDashboardSummary,
  listLiveMarkets,
  listOpportunities,
} from './lib/desktop';
import type {
  DashboardSummary,
  MarketSnapshot,
  Opportunity,
  OpportunityExplanation,
} from './types/opportunity';
import { StatCard } from './components/StatCard';
import { OpportunityTable } from './components/OpportunityTable';
import { AIAnalystPanel } from './components/AIAnalystPanel';
import { MarketFeedPanel } from './components/MarketFeedPanel';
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
  const [loadingDashboard, setLoadingDashboard] = useState(true);
  const [loadingExplanation, setLoadingExplanation] = useState(false);
  const [loadingMarkets, setLoadingMarkets] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [marketError, setMarketError] = useState<string | null>(null);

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
    } catch (err) {
      setMarketError(err instanceof Error ? err.message : 'Unknown error');
    } finally {
      setLoadingMarkets(false);
    }
  }, []);

  const refreshAll = useCallback(async () => {
    await Promise.all([loadDashboard(), loadMarkets()]);
  }, [loadDashboard, loadMarkets]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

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

      <MarketFeedPanel rows={liveMarkets} loading={loadingMarkets} error={marketError} />
    </main>
  );
}
