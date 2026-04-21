// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {IMorpho, MarketParams} from "../../src/interfaces/IMorpho.sol";
import {IMorphoLiquidateCallback} from "../../src/interfaces/IMorphoCallbacks.sol";
import {MockERC20} from "./MockERC20.sol";

contract MockMorpho is IMorpho {
    uint256 public nextSeizedAssets;
    uint256 public nextRepaidAssets;

    address public lastBorrower;
    uint256 public lastSeizedAssetsInput;
    uint256 public lastRepaidSharesInput;

    function setLiquidation(uint256 seizedAssets, uint256 repaidAssets) external {
        nextSeizedAssets = seizedAssets;
        nextRepaidAssets = repaidAssets;
    }

    function liquidate(
        MarketParams memory marketParams,
        address borrower,
        uint256 seizedAssets,
        uint256 repaidShares,
        bytes memory data
    ) external returns (uint256 seizedAssetsOut, uint256 repaidAssetsOut) {
        lastBorrower = borrower;
        lastSeizedAssetsInput = seizedAssets;
        lastRepaidSharesInput = repaidShares;

        seizedAssetsOut = nextSeizedAssets;
        repaidAssetsOut = nextRepaidAssets;

        MockERC20(marketParams.collateralToken).transfer(msg.sender, seizedAssetsOut);

        if (data.length > 0) {
            IMorphoLiquidateCallback(msg.sender).onMorphoLiquidate(repaidAssetsOut, data);
        }

        MockERC20(marketParams.loanToken).transferFrom(msg.sender, address(this), repaidAssetsOut);
    }

    function flashLoan(address, uint256, bytes calldata) external pure {
        revert("NOT_IMPLEMENTED");
    }
}
