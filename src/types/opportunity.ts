export type OpportunityStatus = 'watch' | 'actionable' | 'risky';
export type PositionReviewStatus = 'observed' | 'watch' | 'review';

export interface LiquidationAlertPayload {
  marketUniqueKey: string;
  marketLabel: string;
  borrower: string;
  borrowUsd: number;
  exactLtv: number | null;
  exactLltv: number;
  grossProfitLoanAssets: number | null;
  loanAssetSymbol: string | null;
  blockNumber: number;
  scannedMarkets: number;
  confirmedPositions: number;
}

export interface Opportunity {
  id: string;
  protocol: string;
  chain: string;
  market: string;
  borrower: string;
  debtAsset: string;
  collateralAsset: string;
  borrowUsd: number;
  collateralUsd: number;
  ltvProxy: number;
  lltv: number;
  distanceToLltv: number;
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
  totalBorrowUsd: number;
}

export interface OpportunityExplanation {
  opportunityId: string;
  verdict: string;
  narrative: string;
  primaryRisk: string;
  operatorAction: string;
}

export interface AssistantStatus {
  enabled: boolean;
  model: string | null;
  summary: string;
}

export interface OperatorWalletStatus {
  address: string | null;
  balanceEth: number | null;
  executorAddress: string | null;
  summary: string;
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

export interface MorphoLiquidationCandidate {
  market: MarketSnapshot;
  position: MarketPositionSnapshot;
  confirmation: MorphoPositionConfirmation;
}

export interface MorphoLiquidationCandidateSearchResult {
  found: MorphoLiquidationCandidate | null;
  closest: MorphoLiquidationCandidate | null;
  scannedMarkets: number;
  scannedPositions: number;
  confirmedPositions: number;
  errors: string[];
  summary: string;
}

export type PrivateExecutionStatus =
  | 'simulationFailed'
  | 'submitted'
  | 'pending'
  | 'landed'
  | 'expired'
  | 'reverted';

export interface PrivateExecutionAttempt {
  marketUniqueKey: string;
  borrower: string;
  route: string;
  relay: string;
  executor: string;
  attemptNumber: number;
  retryOfTxHash: string | null;
  status: PrivateExecutionStatus;
  txHash: string | null;
  maxBlockNumber: number | null;
  currentBlockNumber: number;
  minAmountOutRaw: string;
  minProfitRaw: string;
  repaySharesRaw: string;
  gasLimitRaw: string | null;
  maxFeePerGasRaw: string | null;
  maxPriorityFeePerGasRaw: string | null;
  error: string | null;
  summary: string;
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

// ── Preflight types ──────────────────────────────────────────────────────────

export type PreflightRiskFlag =
  | 'positionNotLiquidatable'
  | 'unsupportedRoute'
  | 'insufficientNetProfit'
  | 'zeroDebtAmount'
  | 'marketInactive'
  | 'gasPriceFetchFailed'
  | 'collateralCapExceeded'
  | 'missingTokenDecimals'
  | 'staleMarketState';

export type PreflightConfidence = 'high' | 'medium' | 'low' | 'blocked';

export interface PreflightCostBreakdown {
  /** Conservative gas unit estimate for Phase 4 liquidation. */
  estimatedGasUnits: number;
  /** Max fee per gas used (wei, decimal string). */
  gasPriceWei: string | null;
  /** Total gas cost in wei (decimal string). */
  gasCostWei: string | null;
  /** Gas cost in loan-token units (WETH). */
  gasCostLoanAssets: number | null;
  /** Morpho flash loan fee in bps — always 0. */
  flashloanFeeBps: number;
  /** Morpho flash loan fee in loan-token units — always 0. */
  flashloanFeeLoanAssets: number;
  /** Slippage applied to the collateral→WETH Uniswap V3 swap (bps). */
  slippageBps: number;
  /** Estimated slippage cost in loan-token units. */
  slippageCostLoanAssets: number | null;
  /** Sum of all costs in loan-token units. */
  totalCostLoanAssets: number | null;
}

export interface PreflightResult {
  marketUniqueKey: string;
  borrower: string;
  blockNumber: number;

  // Eligibility
  liquidatable: boolean;
  exactLtv: number | null;
  exactLltv: number;

  // Revenue
  grossProfitLoanAssets: number | null;
  grossProfitLoanAssetsRaw: string;

  // Costs
  costs: PreflightCostBreakdown;

  // Net profit
  netProfitLoanAssets: number | null;
  netProfitWei: string | null;
  minProfitThresholdRaw: string;
  meetsMinProfit: boolean;

  // Risk flags
  riskFlags: PreflightRiskFlag[];
  blockingFlags: PreflightRiskFlag[];

  // Decision
  confidence: PreflightConfidence;
  shouldExecute: boolean;
  decisionReason: string;

  loanAssetSymbol: string | null;
  collateralAssetSymbol: string | null;
  operatorLine: string;
}
