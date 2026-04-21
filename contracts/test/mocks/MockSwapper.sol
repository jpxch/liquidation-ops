// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {MockERC20} from "./MockERC20.sol";

contract MockSwapper {
    function swap(address collateralToken, address loanToken, uint256 collateralAmount, uint256 loanAmount)
        external
        returns (uint256)
    {
        MockERC20(collateralToken).transferFrom(msg.sender, address(this), collateralAmount);
        MockERC20(loanToken).transfer(msg.sender, loanAmount);
        return loanAmount;
    }
}
