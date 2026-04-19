import type { ReactElement } from 'react';
import type { Opportunity, OpportunityExplanation } from '../types/opportunity';

type AIAnalystPanelProps = {
  opportunity: Opportunity | null;
  explanation: OpportunityExplanation | null;
  loading: boolean;
};

function formatUsd(value: number): string {
  return new Intl.NumberFormat('en-US', {
    style: 'currency',
    currency: 'USD',
    maximumFractionDigits: 2,
  }).format(value);
}

export function AIAnalystPanel({
  opportunity,
  explanation,
  loading,
}: AIAnalystPanelProps): ReactElement {
  return (
    <aside className="panel ai-panel">
      <div className="panel__header">
        <div>
          <h2>AI Analyst</h2>
          <p>Deterministic explanation now. Real model integration next.</p>
        </div>
      </div>

      {!opportunity ? (
        <div className="empty-state">Select an opportunity to inspect it.</div>
      ) : loading ? (
        <div className="empty-state">Analyzing candidate…</div>
      ) : (
        <div className="ai-panel__body">
          <div className="detail-grid">
            <div className="detail-card">
              <span className="detail-label">Verdict</span>
              <strong>{explanation?.verdict ?? 'No verdict yet'}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">Projected Net</span>
              <strong>{formatUsd(opportunity.estimatedNetUsd)}</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">Confidence</span>
              <strong>{opportunity.confidenceScore}/100</strong>
            </div>
            <div className="detail-card">
              <span className="detail-label">Health Factor</span>
              <strong>{opportunity.healthFactor.toFixed(2)}</strong>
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
