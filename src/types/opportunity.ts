export type OpportunityStatus = 'watch' | 'actionable' | 'risky';
export type PositionReviewStatus = 'observed' | 'watch' | 'review';

export interface Opportunity {
  id: string;
  protocol: string;
  chain: string;
  market: string;
  borrower: string;
  debtAsset: string;
  collateralAsset: string;
  healthFactor: number;
  estimatedGrossUsd: number;
  estimatedGasUsd: number;
  estimatedSlippageUsd: number;
  estimatedNetUsd: number;
  confidenceScore: number;
  status: OpportunityStatus;
  updatedAt: string;
}

export interface DashboardSummary {
  protocol: string;
  chain: string;
  scanStatus: string;
  relayStatus: string;
  candidateCount: number;
  actionableCount: number;
  totalEstimatedNetUsd: number;
}

export interface OpportunityExplanation {
  opportunityId: string;
  verdict: string;
  narrative: string;
  primaryRisk: string;
  operatorAction: string;
}

export interface MarketSnapshot {
  uniqueKey: string;
  market: string;
  loanAssetSymbol: string;
  collateralAssetSymbol: string;
  borrowAssetsUsd: number;
  supplyAssetsUsd: number;
  liquidityAssetsUsd: number;
  utilization: number;
  lltv: number;
}

export interface MarketPositionSnapshot {
  userAddress: string;
  marketUniqueKey: string;
  marketLabel: string;
  supplyAssets: number;
  supplyAssetsUsd: number;
  borrowAssets: number;
  borrowAssetsUsd: number;
  collateral: number;
  collateralUsd: number;
  lltv: number;
  ltvProxy: number;
  distanceToLltv: number;
  status: PositionReviewStatus;
  statusReason: string;
}

export interface PositionReviewExplanation {
  userAddress: string;
  marketUniqueKey: string;
  verdict: string;
  narrative: string;
  primaryRisk: string;
  operatorAction: string;
}

// ── On-chain confirmation types ──────────────────────────────────────────────

export interface TokenInfo {
  address: string;
  symbol: string | null;
  decimals: number | null;
}

export interface OnchainMarketParams {
  loanToken: string;
  collateralToken: string;
  oracle: string;
  irm: string;
  lltvRaw: string;
  lltv: number;
}

export interface OnchainMarketState {
  totalSupplyAssetsRaw: string;
  totalSupplySharesRaw: string;
  totalBorrowAssetsRaw: string;
  totalBorrowSharesRaw: string;
  expectedTotalBorrowAssetsRaw: string;
  lastUpdate: number;
  feeRaw: string;
  borrowRateRaw: string | null;
  elapsedSeconds: number;
}

export interface BorrowerDebtState {
  borrowSharesRaw: string;
  borrowAssetsRaw: string;
  borrowAssets: number | null;
}

export interface BorrowerCollateralState {
  collateralAssetsRaw: string;
  collateralAssets: number | null;
  collateralValueLoanAssetsRaw: string;
  collateralValueLoanAssets: number | null;
}

export interface OraclePriceInput {
  oracle: string;
  priceRaw: string;
  priceScaleRaw: string;
  collateralUnitPriceInLoanToken: number | null;
}

export interface LiquidationEstimate {
  liquidationIncentiveFactor: number;
  liquidationIncentiveFactorRaw: string;
  repaySharesRaw: string;
  repayAssetsRaw: string;
  repayAssets: number | null;
  seizeCollateralAssetsRaw: string;
  seizeCollateralAssets: number | null;
  seizeValueLoanAssetsRaw: string;
  seizeValueLoanAssets: number | null;
  grossProfitLoanAssetsRaw: string;
  grossProfitLoanAssets: number | null;
  cappedByCollateral: boolean;
}

export interface MorphoPositionConfirmation {
  marketUniqueKey: string;
  borrower: string;
  morpho: string;
  blockNumber: number;
  blockTimestamp: number;
  loanAsset: TokenInfo;
  collateralAsset: TokenInfo;
  marketParams: OnchainMarketParams;
  marketState: OnchainMarketState;
  debtState: BorrowerDebtState;
  collateralState: BorrowerCollateralState;
  oraclePriceInput: OraclePriceInput;
  exactLtv: number | null;
  exactLltv: number;
  liquidatable: boolean;
  liquidationLiveThisBlock: boolean;
  preliminarySeizeProfit: LiquidationEstimate;
  operatorLine: string;
}

// ── AI analysis types ────────────────────────────────────────────────────────

export interface AiRankedPosition {
  userAddress: string;
  /** 1 = highest priority */
  rank: number;
  reason: string;
  suggestedAction: string;
}

export interface AiPositionRanking {
  rows: AiRankedPosition[];
  summary: string;
}

export interface AiEscalationItem {
  userAddress: string;
  /** "critical" | "high" | "medium" */
  urgency: 'critical' | 'high' | 'medium';
  reason: string;
  action: string;
}

export interface AiEscalationReport {
  escalate: AiEscalationItem[];
  summary: string;
}

export interface AiAnomaly {
  userAddress: string;
  description: string;
  /** "critical" | "high" | "medium" | "low" */
  severity: 'critical' | 'high' | 'medium' | 'low';
}

export interface AiAnomalyReport {
  anomalies: AiAnomaly[];
  overallAssessment: string;
}

export interface AiPostmortem {
  whatHappened: string;
  likelyCause: string;
  mitigation: string;
  retryRecommendation: string;
}
