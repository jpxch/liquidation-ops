import type { MarketSnapshot, MorphoPositionConfirmation } from '../types/opportunity';

const SUPPORTED_COLLATERAL_SYMBOLS = new Set(['wstETH', 'weETH', 'rETH']);
const SUPPORTED_DEBT_SYMBOL = 'WETH';

export function isPhase4CompatibleMarket(market: MarketSnapshot | null): boolean {
  if (!market) return false;

  return (
    market.loanAssetSymbol === SUPPORTED_DEBT_SYMBOL &&
    SUPPORTED_COLLATERAL_SYMBOLS.has(market.collateralAssetSymbol)
  );
}

export function isPhase4CompatibleConfirmation(
  confirmation: MorphoPositionConfirmation | null,
): boolean {
  if (!confirmation) return false;

  return (
    confirmation.loanAsset.symbol === SUPPORTED_DEBT_SYMBOL &&
    SUPPORTED_COLLATERAL_SYMBOLS.has(confirmation.collateralAsset.symbol ?? '')
  );
}

export function describePhase4Route(market: MarketSnapshot | null): string {
  if (!market) return 'single Uniswap V3 direct pool into WETH';

  return `${market.collateralAssetSymbol} -> WETH via single Uniswap V3 direct pool`;
}
