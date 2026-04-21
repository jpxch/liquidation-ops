import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AiAnomalyReport,
  AiEscalationReport,
  AiPositionRanking,
  AiPostmortem,
  AssistantStatus,
  DashboardSummary,
  LiquidationAlertPayload,
  MarketPositionSnapshot,
  MarketSnapshot,
  MorphoLiquidationCandidateSearchResult,
  MorphoPositionConfirmation,
  OperatorWalletStatus,
  PreflightResult,
  PrivateExecutionAttempt,
  Opportunity,
  OpportunityExplanation,
  PositionReviewExplanation,
} from '../types/opportunity';

/** Subscribe to background-scanner live liquidation alerts.
 * Returns an unsubscribe function — call it in a useEffect cleanup. */
export function onLiquidationAlert(
  callback: (payload: LiquidationAlertPayload) => void,
): Promise<() => void> {
  return listen<LiquidationAlertPayload>('liquidation-alert', (event) => {
    callback(event.payload);
  });
}

export async function getDashboardSummary(): Promise<DashboardSummary> {
  return invoke<DashboardSummary>('get_dashboard_summary');
}

export async function getAssistantStatus(): Promise<AssistantStatus> {
  return invoke<AssistantStatus>('get_assistant_status');
}

export async function getOperatorWalletStatus(): Promise<OperatorWalletStatus> {
  return invoke<OperatorWalletStatus>('get_operator_wallet_status');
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

export async function findMorphoLiquidationCandidate(): Promise<MorphoLiquidationCandidateSearchResult> {
  return invoke<MorphoLiquidationCandidateSearchResult>('find_morpho_liquidation_candidate');
}

export async function submitPrivateMorphoExecution(
  marketUniqueKey: string,
  userAddress: string,
): Promise<PrivateExecutionAttempt> {
  return invoke<PrivateExecutionAttempt>('submit_private_morpho_execution', {
    marketUniqueKey,
    userAddress,
  });
}

export async function checkPrivateMorphoExecution(
  txHash: string,
  maxBlockNumber: number,
): Promise<PrivateExecutionAttempt> {
  return invoke<PrivateExecutionAttempt>('check_private_morpho_execution', {
    txHash,
    maxBlockNumber,
  });
}

export async function retryPrivateMorphoExecution(
  marketUniqueKey: string,
  userAddress: string,
  previousAttemptNumber: number,
  previousTxHash: string | null,
): Promise<PrivateExecutionAttempt> {
  return invoke<PrivateExecutionAttempt>('retry_private_morpho_execution', {
    marketUniqueKey,
    userAddress,
    previousAttemptNumber,
    previousTxHash,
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

// ── Preflight ─────────────────────────────────────────────────────────────────

export async function runPreflight(
  marketUniqueKey: string,
  userAddress: string,
): Promise<PreflightResult> {
  return invoke<PreflightResult>('run_preflight', { marketUniqueKey, userAddress });
}
