// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {IUniswapV3SwapRouterMinimal} from "../../src/interfaces/IUniswapV3SwapRouterMinimal.sol";
import {MockERC20} from "./MockERC20.sol";

contract MockUniswapV3Router is IUniswapV3SwapRouterMinimal {
    uint24 public expectedFee;
    uint256 public nextAmountOut;

    function setSwap(uint24 fee, uint256 amountOut) external {
        expectedFee = fee;
        nextAmountOut = amountOut;
    }

    function exactInputSingle(ExactInputSingleParams calldata params) external payable returns (uint256 amountOut) {
        require(params.fee == expectedFee, "FEE");
        require(params.amountOutMinimum <= nextAmountOut, "SLIPPAGE");

        MockERC20(params.tokenIn).transferFrom(msg.sender, address(this), params.amountIn);
        MockERC20(params.tokenOut).transfer(params.recipient, nextAmountOut);

        return nextAmountOut;
    }
}
