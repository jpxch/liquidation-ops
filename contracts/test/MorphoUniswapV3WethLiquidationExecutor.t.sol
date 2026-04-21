// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {MarketParams} from "../src/interfaces/IMorpho.sol";
import {MorphoUniswapV3WethLiquidationExecutor} from "../src/MorphoUniswapV3WethLiquidationExecutor.sol";
import {MockERC20} from "./mocks/MockERC20.sol";
import {MockMorpho} from "./mocks/MockMorpho.sol";
import {MockUniswapV3Router} from "./mocks/MockUniswapV3Router.sol";

contract MorphoUniswapV3WethLiquidationExecutorTest {
    MockERC20 private weth;
    MockERC20 private collateralToken;
    MockERC20 private usdc;
    MockMorpho private morpho;
    MockUniswapV3Router private router;
    MorphoUniswapV3WethLiquidationExecutor private executor;
    MarketParams private wethMarket;

    address private constant BORROWER = address(0xB0B);
    uint24 private constant WSTETH_WETH_FEE = 100;

    function setUp() public {
        weth = new MockERC20("Wrapped Ether", "WETH", 18);
        collateralToken = new MockERC20("Wrapped liquid staked Ether", "wstETH", 18);
        usdc = new MockERC20("USD Coin", "USDC", 6);
        morpho = new MockMorpho();
        router = new MockUniswapV3Router();
        executor = new MorphoUniswapV3WethLiquidationExecutor(morpho, router, address(weth), address(this));
        executor.setCollateralRoute(address(collateralToken), WSTETH_WETH_FEE, true);

        wethMarket = MarketParams({
            loanToken: address(weth),
            collateralToken: address(collateralToken),
            oracle: address(0x0A),
            irm: address(0x0B),
            lltv: 860_000_000_000_000_000
        });
    }

    function testExecutesSinglePathUnwindIntoWeth() public {
        uint256 seizedCollateral = 10 ether;
        uint256 repaidAssets = 5 ether;
        uint256 amountOut = 6.2 ether;

        morpho.setLiquidation(seizedCollateral, repaidAssets);
        collateralToken.mint(address(morpho), seizedCollateral);
        weth.mint(address(router), amountOut);
        router.setSwap(WSTETH_WETH_FEE, amountOut);

        (uint256 seized, uint256 repaid, uint256 profit) = executor.execute(
            MorphoUniswapV3WethLiquidationExecutor.ExecuteParams({
                marketParams: wethMarket,
                borrower: BORROWER,
                seizedAssets: seizedCollateral,
                repaidShares: 0,
                minAmountOut: repaidAssets,
                minProfitAssets: 1 ether,
                deadline: block.timestamp + 1 hours
            })
        );

        require(seized == seizedCollateral, "seized");
        require(repaid == repaidAssets, "repaid");
        require(profit == 1.2 ether, "profit");
        require(weth.balanceOf(address(this)) == 1.2 ether, "operator profit");
        require(weth.balanceOf(address(morpho)) == repaidAssets, "morpho repaid");
        require(collateralToken.balanceOf(address(router)) == seizedCollateral, "router collateral");
    }

    function testRevertsForUnsupportedLoanToken() public {
        MarketParams memory usdcMarket = MarketParams({
            loanToken: address(usdc),
            collateralToken: address(collateralToken),
            oracle: address(0x0A),
            irm: address(0x0B),
            lltv: 860_000_000_000_000_000
        });

        try this.executeUnsupportedLoan(usdcMarket) {
            revert("EXPECTED_REVERT");
        } catch (bytes memory) {}
    }

    function executeUnsupportedLoan(MarketParams memory marketParams) external {
        executor.execute(
            MorphoUniswapV3WethLiquidationExecutor.ExecuteParams({
                marketParams: marketParams,
                borrower: BORROWER,
                seizedAssets: 1 ether,
                repaidShares: 0,
                minAmountOut: 1 ether,
                minProfitAssets: 0,
                deadline: block.timestamp + 1 hours
            })
        );
    }
}
