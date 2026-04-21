# Liquidation Ops

Desktop operator console plus a narrow on-chain execution contract for Morpho liquidation review.

## Phase 3 Execution Contract

The minimal Morpho liquidation executor lives at `contracts/src/MorphoLiquidationExecutor.sol`.

It is intentionally single-purpose:

- accepts Morpho market params, borrower, repay/seize input, swap target, swap calldata, slippage floor, profit floor, and deadline
- calls `Morpho.liquidate(...)` with liquidation callback data
- receives seized collateral in `onMorphoLiquidate(...)`
- swaps the seized collateral into the market loan asset through the supplied swap target/calldata
- approves Morpho for the exact callback `repaidAssets`
- reverts if swap output cannot repay Morpho or if final profit is below `minProfitAssets`
- transfers loan-asset profit, and any collateral dust, to the configured operator wallet

The swap route is still an off-chain/operator responsibility. For production, build calldata from the selected route and set conservative `minSwapOutputAssets`, `minProfitAssets`, and `deadline` values before submission.

Run the contract tests with:

```sh
forge test
```

## Phase 4 Route Lock

The first production unwind lane is intentionally narrow:

- collateral family: `wstETH`, `weETH`, `rETH`
- debt asset: `WETH`
- venue/path: Uniswap V3 `exactInputSingle` on one direct collateral -> WETH pool

The Phase 4 contract lives at `contracts/src/MorphoUniswapV3WethLiquidationExecutor.sol`.

In plain English:

> If we seize supported LST collateral, we unwind it through a single Uniswap V3 direct pool back into WETH.

## Phase 5 Private Submission

The desktop app can now submit the selected Phase 4 execution as a Flashbots private transaction and track whether it:

- failed simulation before submission
- is still pending
- landed
- reverted on-chain
- expired without inclusion

Retries are now explicit in the app:

- each retry re-confirms the borrower on-chain
- each retry signs a fresh private transaction
- the priority fee is bumped by `+2 gwei` per retry attempt
- the app records which transaction hash the retry replaced operationally

Required environment for live private submission:

- `MORPHO_RPC_URL`
- `PHASE4_EXECUTOR_ADDRESS`
- `OPERATOR_PRIVATE_KEY`

Optional tuning:

- `FLASHBOTS_AUTH_PRIVATE_KEY`
- `FLASHBOTS_RELAY_URL` (defaults to `https://relay.flashbots.net`)
- `PRIVATE_TX_MAX_BLOCKS` (defaults to `5`)
- `EXECUTION_PRIORITY_FEE_GWEI` (defaults to `3`)
- `EXECUTION_MIN_PROFIT_WEI`

## Operator Setup

Local AI briefings now use the OpenAI Responses API and default to `gpt-5.4`.

Recommended environment:

- `OPENAI_API_KEY`
- `OPENAI_MODEL` (defaults to `gpt-5.4`)
- `MORPHO_RPC_URL`
- `PHASE4_EXECUTOR_ADDRESS`
- `OPERATOR_PRIVATE_KEY`

The desktop status panels now tell you which private-execution variables are missing and when the app has fallen back from invalid config values to safe defaults.

## Project Checks

Run the repository quality gate with:

```sh
pnpm check
```

That runs:

- TypeScript type-checking
- Rust formatting checks
- Rust `clippy` with warnings treated as errors
- Foundry contract tests
