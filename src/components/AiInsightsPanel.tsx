import { useState, type ReactElement, type FormEvent } from 'react';
import {
  aiPostmortem,
  aiRankPositions,
  aiSpotAnomalies,
  aiSuggestEscalations,
} from '../lib/desktop';
import type {
  AiAnomalyReport,
  AiEscalationReport,
  AiPositionRanking,
  AiPostmortem,
  AssistantStatus,
  MarketSnapshot,
} from '../types/opportunity';

type Tab = 'ranking' | 'escalations' | 'anomalies' | 'postmortem';

type AiInsightsPanelProps = {
  assistantStatus: AssistantStatus | null;
  selectedMarket: MarketSnapshot | null;
};

const URGENCY_CLASS: Record<string, string> = {
  critical: 'badge badge--red',
  high: 'badge badge--amber',
  medium: 'badge badge--cyan',
};

const SEVERITY_CLASS: Record<string, string> = {
  critical: 'badge badge--red',
  high: 'badge badge--amber',
  medium: 'badge badge--cyan',
  low: 'badge badge--muted',
};

export function AiInsightsPanel({
  assistantStatus,
  selectedMarket,
}: AiInsightsPanelProps): ReactElement {
  const [activeTab, setActiveTab] = useState<Tab>('ranking');

  const [ranking, setRanking] = useState<AiPositionRanking | null>(null);
  const [escalations, setEscalations] = useState<AiEscalationReport | null>(null);
  const [anomalies, setAnomalies] = useState<AiAnomalyReport | null>(null);
  const [postmortem, setPostmortem] = useState<AiPostmortem | null>(null);
  const [postmortemInput, setPostmortemInput] = useState('');

  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function runAnalysis(): Promise<void> {
    if (!selectedMarket) return;
    setLoading(true);
    setError(null);

    try {
      if (activeTab === 'ranking') {
        const result = await aiRankPositions(selectedMarket.uniqueKey, selectedMarket.lltv);
        setRanking(result);
      } else if (activeTab === 'escalations') {
        const result = await aiSuggestEscalations(selectedMarket.uniqueKey, selectedMarket.lltv);
        setEscalations(result);
      } else if (activeTab === 'anomalies') {
        const result = await aiSpotAnomalies(selectedMarket.uniqueKey, selectedMarket.lltv);
        setAnomalies(result);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }

  async function runPostmortem(e: FormEvent): Promise<void> {
    e.preventDefault();
    if (!postmortemInput.trim()) return;
    setLoading(true);
    setError(null);

    try {
      const result = await aiPostmortem(postmortemInput);
      setPostmortem(result);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }

  return (
    <section className="panel ai-insights-panel">
      <div className="panel__header">
        <div>
          <h2>AI Insights</h2>
          <p>
            {assistantStatus?.enabled
              ? selectedMarket
                ? `Analysing ${selectedMarket.market} with ${assistantStatus.model ?? 'OpenAI'}`
                : 'Select a market above to enable analysis.'
              : assistantStatus?.summary ?? 'Checking assistant status…'}
          </p>
        </div>
        <span className={`assistant-chip${assistantStatus?.enabled ? ' assistant-chip--live' : ''}`}>
          {assistantStatus?.enabled
            ? `Live AI${assistantStatus.model ? ` · ${assistantStatus.model}` : ''}`
            : 'Fallback'}
        </span>
      </div>

      <nav className="ai-insights-panel__tabs">
        {(['ranking', 'escalations', 'anomalies', 'postmortem'] as Tab[]).map((tab) => (
          <button
            key={tab}
            className={`ai-tab-btn${activeTab === tab ? ' ai-tab-btn--active' : ''}`}
            onClick={() => {
              setActiveTab(tab);
              setError(null);
            }}
          >
            {tab.charAt(0).toUpperCase() + tab.slice(1)}
          </button>
        ))}
      </nav>

      <div className="ai-insights-panel__body">
        {error ? <div className="error-banner">{error}</div> : null}

        {activeTab === 'postmortem' ? (
          <PostmortemTab
            assistantEnabled={assistantStatus?.enabled ?? false}
            input={postmortemInput}
            onInputChange={setPostmortemInput}
            onSubmit={(e) => void runPostmortem(e)}
            loading={loading}
            result={postmortem}
          />
        ) : (
          <>
            {!assistantStatus?.enabled ? (
              <div className="assistant-note">
                The live assistant is not configured yet. Add `OPENAI_API_KEY` to unlock ranking,
                escalations, anomaly scans, and postmortems.
              </div>
            ) : null}
            <button
              className="ai-run-btn"
              onClick={() => void runAnalysis()}
              disabled={!selectedMarket || loading || !assistantStatus?.enabled}
            >
              {loading ? 'Running…' : `Run ${activeTab}`}
            </button>

            {!selectedMarket && <div className="empty-state">Select a market to run analysis.</div>}

            {activeTab === 'ranking' && ranking && <RankingResult data={ranking} />}
            {activeTab === 'escalations' && escalations && <EscalationsResult data={escalations} />}
            {activeTab === 'anomalies' && anomalies && <AnomaliesResult data={anomalies} />}
          </>
        )}
      </div>
    </section>
  );
}

// ── sub-views ─────────────────────────────────────────────────────────────────

function RankingResult({ data }: { data: AiPositionRanking }): ReactElement {
  return (
    <div className="ai-result">
      <p className="ai-result__summary">{data.summary}</p>
      <ol className="ai-ranked-list">
        {data.rows.map((row) => (
          <li key={row.userAddress} className="ai-ranked-row">
            <span className="ai-ranked-row__rank">#{row.rank}</span>
            <div className="ai-ranked-row__body">
              <code className="ai-ranked-row__address">{row.userAddress}</code>
              <p className="ai-ranked-row__reason">{row.reason}</p>
              <p className="ai-ranked-row__action">
                <strong>Action:</strong> {row.suggestedAction}
              </p>
            </div>
          </li>
        ))}
      </ol>
    </div>
  );
}

function EscalationsResult({ data }: { data: AiEscalationReport }): ReactElement {
  return (
    <div className="ai-result">
      <p className="ai-result__summary">{data.summary}</p>
      {data.escalate.length === 0 ? (
        <div className="empty-state">No escalations needed right now.</div>
      ) : (
        <ul className="ai-escalation-list">
          {data.escalate.map((item) => (
            <li key={item.userAddress} className="ai-escalation-item">
              <div className="ai-escalation-item__header">
                <code className="ai-ranked-row__address">{item.userAddress}</code>
                <span className={URGENCY_CLASS[item.urgency] ?? 'badge badge--muted'}>
                  {item.urgency}
                </span>
              </div>
              <p>{item.reason}</p>
              <p>
                <strong>Action:</strong> {item.action}
              </p>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function AnomaliesResult({ data }: { data: AiAnomalyReport }): ReactElement {
  return (
    <div className="ai-result">
      <p className="ai-result__summary">{data.overallAssessment}</p>
      {data.anomalies.length === 0 ? (
        <div className="empty-state">No anomalies detected.</div>
      ) : (
        <ul className="ai-anomaly-list">
          {data.anomalies.map((item) => (
            <li key={item.userAddress} className="ai-anomaly-item">
              <div className="ai-escalation-item__header">
                <code className="ai-ranked-row__address">{item.userAddress}</code>
                <span className={SEVERITY_CLASS[item.severity] ?? 'badge badge--muted'}>
                  {item.severity}
                </span>
              </div>
              <p>{item.description}</p>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

type PostmortemTabProps = {
  assistantEnabled: boolean;
  input: string;
  onInputChange: (v: string) => void;
  onSubmit: (e: FormEvent) => void;
  loading: boolean;
  result: AiPostmortem | null;
};

function PostmortemTab({
  assistantEnabled,
  input,
  onInputChange,
  onSubmit,
  loading,
  result,
}: PostmortemTabProps): ReactElement {
  return (
    <div className="postmortem-tab">
      <form className="postmortem-form" onSubmit={onSubmit}>
        <label className="postmortem-form__label" htmlFor="postmortem-input">
          Describe the failed attempt (market, position, what happened, error message):
        </label>
        {!assistantEnabled ? (
          <div className="assistant-note">
            The live assistant is disabled right now, so postmortems are unavailable until
            `OPENAI_API_KEY` is configured.
          </div>
        ) : null}
        <textarea
          id="postmortem-input"
          className="postmortem-form__textarea"
          value={input}
          onChange={(e) => onInputChange(e.target.value)}
          rows={5}
          placeholder="e.g. Attempted to liquidate 0xabc… on wstETH/USDC at block 21_345_000. Transaction reverted with 'not liquidatable'. Health factor was 0.994 at the time of submission."
        />
        <button
          type="submit"
          className="ai-run-btn"
          disabled={!assistantEnabled || !input.trim() || loading}
        >
          {loading ? 'Analysing…' : 'Generate Postmortem'}
        </button>
      </form>

      {result && (
        <div className="ai-result postmortem-result">
          <div className="postmortem-block">
            <h4>What happened</h4>
            <p>{result.whatHappened}</p>
          </div>
          <div className="postmortem-block">
            <h4>Likely cause</h4>
            <p>{result.likelyCause}</p>
          </div>
          <div className="postmortem-block">
            <h4>Mitigation</h4>
            <p>{result.mitigation}</p>
          </div>
          <div className="postmortem-block">
            <h4>Retry recommendation</h4>
            <p>{result.retryRecommendation}</p>
          </div>
        </div>
      )}
    </div>
  );
}
