import { invoke } from "@tauri-apps/api/core";
import type {
  DashboardSummary,
  MarketSnapshot,
  Opportunity,
  OpportunityExplanation,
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