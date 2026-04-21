import type { ReactElement } from 'react';
import type { AssistantStatus, Opportunity, OpportunityExplanation } from '../types/opportunity';

type AIAnalystPanelProps = {
  assistantStatus: AssistantStatus | null;
  opportunity: Opportunity | null;
  explanation: OpportunityExplanation | null;
  source: 'live' | 'fallback' | null;
  note: string | null;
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

export function AIAnalystPanel({
  assistantStatus,
  opportunity,
  explanation,
  source,
  note,
  loading,
}: AIAnalystPanelProps): ReactElement {
  return (
    <aside className="panel ai-panel">
      <div className="panel__header">
        <div>
          <h2>AI Analyst</h2>
          <p>
            {source === 'live'
              ? 'Live OpenAI briefing for the selected borrower.'
              : assistantStatus?.enabled
                ? 'Local fallback briefing while the live assistant is unavailable.'
                : 'Local fallback briefing until the live assistant is configured.'}
          </p>
        </div>
        <span className={`assistant-chip${source === 'live' ? ' assistant-chip--live' : ''}`}>
          {source === 'live'
            ? `Live AI${assistantStatus?.model ? ` · ${assistantStatus.model}` : ''}`
            : 'Fallback'}
        </span>
      </div>

      {!opportunity ? (
        <div className="empty-state">Select an opportunity to inspect it.</div>
      ) : loading ? (
        <div className="empty-state">Analyzing candidate…</div>
      ) : (
        <div className="ai-panel__body">
          {note ? <div className="assistant-note">{note}</div> : null}

          <div className="detail-grid">
            <div className="detail-card">
              <span className="detail-label">Verdict</span>
              <strong>{explanation?.verdict ?? 'No verdict yet'}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">Borrow USD</span>
              <strong>{formatUsd(opportunity.borrowUsd)}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">Proxy LTV</span>
              <strong>{formatPercent(opportunity.ltvProxy)}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">Gap to LLTV</span>
              <strong>{formatGap(opportunity.distanceToLltv)}</strong>
            </div>
          </div>

          <section className="analysis-block">
            <h3>Why it looks this way</h3>
            <p>{explanation?.narrative}</p>
          </section>

          <section className="analysis-block">
            <h3>Primary risk</h3>
            <p>{explanation?.primaryRisk}</p>
          </section>

          <section className="analysis-block">
            <h3>Recommended operator action</h3>
            <p>{explanation?.operatorAction}</p>
          </section>
        </div>
      )}
    </aside>
  );
}
