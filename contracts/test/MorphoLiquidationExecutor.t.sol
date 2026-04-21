// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {MarketParams} from "../src/interfaces/IMorpho.sol";
import {MorphoLiquidationExecutor} from "../src/MorphoLiquidationExecutor.sol";
import {MockERC20} from "./mocks/MockERC20.sol";
import {MockMorpho} from "./mocks/MockMorpho.sol";
import {MockSwapper} from "./mocks/MockSwapper.sol";

contract MorphoLiquidationExecutorTest {
    MockERC20 private loanToken;
    MockERC20 private collateralToken;
    MockMorpho private morpho;
    MockSwapper private swapper;
    MorphoLiquidationExecutor private executor;
    MarketParams private marketParams;

    address private constant BORROWER = address(0xB0B);

    function setUp() public {
        loanToken = new MockERC20("Mock USDC", "mUSDC", 6);
        collateralToken = new MockERC20("Mock wstETH", "mwstETH", 18);
        morpho = new MockMorpho();
        swapper = new MockSwapper();
        executor = new MorphoLiquidationExecutor(morpho, address(this));

        marketParams = MarketParams({
            loanToken: address(loanToken),
            collateralToken: address(collateralToken),
            oracle: address(0x0A),
            irm: address(0x0B),
            lltv: 860_000_000_000_000_000
        });
    }

    function testExecutesProfitableCallbackLiquidation() public {
        uint256 seizedCollateral = 10 ether;
        uint256 repaidAssets = 100_000_000;
        uint256 swapOutput = 122_000_000;

        morpho.setLiquidation(seizedCollateral, repaidAssets);
        collateralToken.mint(address(morpho), seizedCollateral);
        loanToken.mint(address(swapper), swapOutput);

        (uint256 seized, uint256 repaid, uint256 profit) =
            executor.execute(_params(seizedCollateral, 0, swapOutput, repaidAssets, 20_000_000));

        require(seized == seizedCollateral, "seized");
        require(repaid == repaidAssets, "repaid");
        require(profit == 22_000_000, "profit");
        require(loanToken.balanceOf(address(this)) == 22_000_000, "operator profit");
        require(loanToken.balanceOf(address(morpho)) == repaidAssets, "morpho repaid");
        require(collateralToken.balanceOf(address(swapper)) == seizedCollateral, "swapper collateral");
        require(collateralToken.balanceOf(address(executor)) == 0, "executor collateral dust");
        require(loanToken.balanceOf(address(executor)) == 0, "executor loan dust");
    }

    function testRevertsWhenProfitIsBelowMinimum() public {
        uint256 seizedCollateral = 10 ether;
        uint256 repaidAssets = 100_000_000;
        uint256 swapOutput = 101_000_000;

        morpho.setLiquidation(seizedCollateral, repaidAssets);
        collateralToken.mint(address(morpho), seizedCollateral);
        loanToken.mint(address(swapper), swapOutput);

        try this.executeWithMinimumProfit(seizedCollateral, repaidAssets, swapOutput, 2_000_000) {
            revert("EXPECTED_REVERT");
        } catch (bytes memory) {
            require(loanToken.balanceOf(address(morpho)) == 0, "morpho should not keep loan");
            require(collateralToken.balanceOf(address(morpho)) == seizedCollateral, "morpho collateral restored");
            require(loanToken.balanceOf(address(swapper)) == swapOutput, "swapper loan restored");
        }
    }

    function testRevertsWhenCallbackIsNotFromMorpho() public {
        try executor.onMorphoLiquidate(0, "") {
            revert("EXPECTED_REVERT");
        } catch (bytes memory) {}
    }

    function executeWithMinimumProfit(
        uint256 seizedCollateral,
        uint256 repaidAssets,
        uint256 swapOutput,
        uint256 minProfit
    ) external {
        executor.execute(_params(seizedCollateral, 0, swapOutput, repaidAssets, minProfit));
    }

    function _params(
        uint256 seizedAssets,
        uint256 repaidShares,
        uint256 swapOutput,
        uint256 minSwapOutput,
        uint256 minProfit
    ) private view returns (MorphoLiquidationExecutor.ExecuteParams memory) {
        return MorphoLiquidationExecutor.ExecuteParams({
            marketParams: marketParams,
            borrower: BORROWER,
            seizedAssets: seizedAssets,
            repaidShares: repaidShares,
            swapTarget: address(swapper),
            swapData: abi.encodeCall(
                MockSwapper.swap, (address(collateralToken), address(loanToken), seizedAssets, swapOutput)
            ),
            minSwapOutputAssets: minSwapOutput,
            minProfitAssets: minProfit,
            deadline: block.timestamp + 1 hours
        });
    }
}
