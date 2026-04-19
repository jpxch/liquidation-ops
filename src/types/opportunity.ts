export type OpportunityStatus = "watch" | "actionable" | "risky";
export type PositionReviewStatus = "observed" | "watch" | "review";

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