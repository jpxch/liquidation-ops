import { invoke } from "@tauri-apps/api/core";
import type {
  DashboardSummary,
  MarketPositionSnapshot,
  MarketSnapshot,
  Opportunity,
  OpportunityExplanation,
  PositionReviewExplanation,
} from "../types/opportunity";

export async function getDashboardSummary(): Promise<DashboardSummary> {
  return invoke<DashboardSummary>("get_dashboard_summary");
}

export async function listOpportunities(): Promise<Opportunity[]> {
  return invoke<Opportunity[]>("list_opportunities");
}

export async function explainOpportunity(
  id: string,
): Promise<OpportunityExplanation> {
  return invoke<OpportunityExplanation>("explain_opportunity", { id });
}

export async function listLiveMarkets(): Promise<MarketSnapshot[]> {
  return invoke<MarketSnapshot[]>("list_live_markets");
}

export async function listMarketPositions(
  marketUniqueKey: string,
  marketLltv: number,
): Promise<MarketPositionSnapshot[]> {
  return invoke<MarketPositionSnapshot[]>("list_market_positions", {
    marketUniqueKey,
    marketLltv,
  });
}

export async function explainMarketPosition(
  marketUniqueKey: string,
  marketLltv: number,
  userAddress: string,
): Promise<PositionReviewExplanation> {
  return invoke<PositionReviewExplanation>("explain_market_position", {
    marketUniqueKey,
    marketLltv,
    userAddress,
  });
}