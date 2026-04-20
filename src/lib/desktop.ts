import { invoke } from '@tauri-apps/api/core';
import type {
  AiAnomalyReport,
  AiEscalationReport,
  AiPositionRanking,
  AiPostmortem,
  DashboardSummary,
  MarketPositionSnapshot,
  MarketSnapshot,
  MorphoPositionConfirmation,
  Opportunity,
  OpportunityExplanation,
  PositionReviewExplanation,
} from '../types/opportunity';

export async function getDashboardSummary(): Promise<DashboardSummary> {
  return invoke<DashboardSummary>('get_dashboard_summary');
}

export async function listOpportunities(): Promise<Opportunity[]> {
  return invoke<Opportunity[]>('list_opportunities');
}

export async function explainOpportunity(id: string): Promise<OpportunityExplanation> {
  return invoke<OpportunityExplanation>('explain_opportunity', { id });
}

export async function listLiveMarkets(): Promise<MarketSnapshot[]> {
  return invoke<MarketSnapshot[]>('list_live_markets');
}

export async function listMarketPositions(
  marketUniqueKey: string,
  marketLltv: number,
): Promise<MarketPositionSnapshot[]> {
  return invoke<MarketPositionSnapshot[]>('list_market_positions', {
    marketUniqueKey,
    marketLltv,
  });
}

export async function explainMarketPosition(
  marketUniqueKey: string,
  marketLltv: number,
  userAddress: string,
): Promise<PositionReviewExplanation> {
  return invoke<PositionReviewExplanation>('explain_market_position', {
    marketUniqueKey,
    marketLltv,
    userAddress,
  });
}

export async function confirmMorphoPosition(
  marketUniqueKey: string,
  userAddress: string,
): Promise<MorphoPositionConfirmation> {
  return invoke<MorphoPositionConfirmation>('confirm_morpho_position', {
    marketUniqueKey,
    userAddress,
  });
}

// ── AI commands ───────────────────────────────────────────────────────────────

export async function aiExplainOpportunity(id: string): Promise<OpportunityExplanation> {
  return invoke<OpportunityExplanation>('ai_explain_opportunity', { id });
}

export async function aiExplainPosition(
  marketUniqueKey: string,
  marketLltv: number,
  userAddress: string,
): Promise<PositionReviewExplanation> {
  return invoke<PositionReviewExplanation>('ai_explain_position', {
    marketUniqueKey,
    marketLltv,
    userAddress,
  });
}

export async function aiRankPositions(
  marketUniqueKey: string,
  marketLltv: number,
): Promise<AiPositionRanking> {
  return invoke<AiPositionRanking>('ai_rank_positions', {
    marketUniqueKey,
    marketLltv,
  });
}

export async function aiSuggestEscalations(
  marketUniqueKey: string,
  marketLltv: number,
): Promise<AiEscalationReport> {
  return invoke<AiEscalationReport>('ai_suggest_escalations', {
    marketUniqueKey,
    marketLltv,
  });
}

export async function aiSpotAnomalies(
  marketUniqueKey: string,
  marketLltv: number,
): Promise<AiAnomalyReport> {
  return invoke<AiAnomalyReport>('ai_spot_anomalies', {
    marketUniqueKey,
    marketLltv,
  });
}

export async function aiPostmortem(attemptSummary: string): Promise<AiPostmortem> {
  return invoke<AiPostmortem>('ai_postmortem', { attemptSummary });
}
