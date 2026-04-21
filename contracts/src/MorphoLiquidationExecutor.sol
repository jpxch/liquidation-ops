// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {IERC20Minimal} from "./interfaces/IERC20Minimal.sol";
import {IMorpho, MarketParams} from "./interfaces/IMorpho.sol";
import {IMorphoLiquidateCallback} from "./interfaces/IMorphoCallbacks.sol";

contract MorphoLiquidationExecutor is IMorphoLiquidateCallback {
    error DeadlineExpired();
    error InvalidAddress();
    error InvalidExecutionInput();
    error NotOperator();
    error OnlyMorpho();
    error NoActiveExecution();
    error NoCollateralSeized();
    error SwapTargetHasNoCode();
    error SwapFailed();
    error InsufficientSwapOutput(uint256 receivedAssets, uint256 minAssets);
    error InsufficientRepayAssets(uint256 receivedAssets, uint256 repaidAssets);
    error ProfitTooLow(uint256 profitAssets, uint256 minProfitAssets);
    error TokenTransferFailed();

    struct ExecuteParams {
        MarketParams marketParams;
        address borrower;
        uint256 seizedAssets;
        uint256 repaidShares;
        address swapTarget;
        bytes swapData;
        uint256 minSwapOutputAssets;
        uint256 minProfitAssets;
        uint256 deadline;
    }

    struct CallbackData {
        address collateralToken;
        address loanToken;
        address swapTarget;
        bytes swapData;
        uint256 minSwapOutputAssets;
        uint256 collateralBalanceBefore;
    }

    event OperatorWalletUpdated(address indexed oldWallet, address indexed newWallet);
    event LiquidationExecuted(
        address indexed borrower,
        address indexed loanToken,
        address indexed collateralToken,
        uint256 seizedAssets,
        uint256 repaidAssets,
        uint256 profitAssets
    );

    IMorpho public immutable morpho;
    address public operatorWallet;

    bool private activeLiquidation;

    constructor(IMorpho morpho_, address operatorWallet_) {
        if (address(morpho_) == address(0) || operatorWallet_ == address(0)) revert InvalidAddress();

        morpho = morpho_;
        operatorWallet = operatorWallet_;
    }

    modifier onlyOperator() {
        if (msg.sender != operatorWallet) revert NotOperator();
        _;
    }

    function setOperatorWallet(address newOperatorWallet) external onlyOperator {
        if (newOperatorWallet == address(0)) revert InvalidAddress();

        emit OperatorWalletUpdated(operatorWallet, newOperatorWallet);
        operatorWallet = newOperatorWallet;
    }

    function execute(ExecuteParams calldata params)
        external
        onlyOperator
        returns (uint256 seizedAssets, uint256 repaidAssets, uint256 profitAssets)
    {
        _validate(params);

        IERC20Minimal loanToken = IERC20Minimal(params.marketParams.loanToken);
        IERC20Minimal collateralToken = IERC20Minimal(params.marketParams.collateralToken);

        uint256 loanBalanceBefore = loanToken.balanceOf(address(this));
        uint256 collateralBalanceBefore = collateralToken.balanceOf(address(this));

        CallbackData memory callbackData = CallbackData({
            collateralToken: params.marketParams.collateralToken,
            loanToken: params.marketParams.loanToken,
            swapTarget: params.swapTarget,
            swapData: params.swapData,
            minSwapOutputAssets: params.minSwapOutputAssets,
            collateralBalanceBefore: collateralBalanceBefore
        });

        activeLiquidation = true;
        (seizedAssets, repaidAssets) = morpho.liquidate(
            params.marketParams, params.borrower, params.seizedAssets, params.repaidShares, abi.encode(callbackData)
        );
        activeLiquidation = false;

        uint256 loanBalanceAfter = loanToken.balanceOf(address(this));
        if (loanBalanceAfter > loanBalanceBefore) {
            profitAssets = loanBalanceAfter - loanBalanceBefore;
        }

        if (profitAssets < params.minProfitAssets) revert ProfitTooLow(profitAssets, params.minProfitAssets);

        uint256 collateralBalanceAfter = collateralToken.balanceOf(address(this));
        if (collateralBalanceAfter > collateralBalanceBefore) {
            _safeTransfer(
                params.marketParams.collateralToken, operatorWallet, collateralBalanceAfter - collateralBalanceBefore
            );
        }

        if (profitAssets > 0) {
            _safeTransfer(params.marketParams.loanToken, operatorWallet, profitAssets);
        }

        emit LiquidationExecuted(
            params.borrower,
            params.marketParams.loanToken,
            params.marketParams.collateralToken,
            seizedAssets,
            repaidAssets,
            profitAssets
        );
    }

    function onMorphoLiquidate(uint256 repaidAssets, bytes calldata data) external override {
        if (msg.sender != address(morpho)) revert OnlyMorpho();
        if (!activeLiquidation) revert NoActiveExecution();

        CallbackData memory callbackData = abi.decode(data, (CallbackData));
        IERC20Minimal collateralToken = IERC20Minimal(callbackData.collateralToken);
        IERC20Minimal loanToken = IERC20Minimal(callbackData.loanToken);

        uint256 collateralBalance = collateralToken.balanceOf(address(this));
        if (collateralBalance <= callbackData.collateralBalanceBefore) revert NoCollateralSeized();

        uint256 collateralToSwap = collateralBalance - callbackData.collateralBalanceBefore;
        uint256 loanBalanceBefore = loanToken.balanceOf(address(this));

        _safeApprove(callbackData.collateralToken, callbackData.swapTarget, 0);
        _safeApprove(callbackData.collateralToken, callbackData.swapTarget, collateralToSwap);
        _callSwapTarget(callbackData.swapTarget, callbackData.swapData);
        _safeApprove(callbackData.collateralToken, callbackData.swapTarget, 0);

        uint256 loanBalanceAfter = loanToken.balanceOf(address(this));
        uint256 receivedAssets = loanBalanceAfter > loanBalanceBefore ? loanBalanceAfter - loanBalanceBefore : 0;

        if (receivedAssets < callbackData.minSwapOutputAssets) {
            revert InsufficientSwapOutput(receivedAssets, callbackData.minSwapOutputAssets);
        }

        if (receivedAssets < repaidAssets) revert InsufficientRepayAssets(receivedAssets, repaidAssets);

        _safeApprove(callbackData.loanToken, address(morpho), 0);
        _safeApprove(callbackData.loanToken, address(morpho), repaidAssets);
    }

    function _validate(ExecuteParams calldata params) private view {
        if (params.deadline != 0 && block.timestamp > params.deadline) revert DeadlineExpired();
        if (params.borrower == address(0) || params.swapTarget == address(0)) revert InvalidAddress();
        if (params.marketParams.loanToken == address(0) || params.marketParams.collateralToken == address(0)) {
            revert InvalidAddress();
        }
        if ((params.seizedAssets == 0) == (params.repaidShares == 0)) revert InvalidExecutionInput();
        if (params.swapTarget.code.length == 0) revert SwapTargetHasNoCode();
    }

    function _callSwapTarget(address swapTarget, bytes memory swapData) private {
        (bool success, bytes memory returnData) = swapTarget.call(swapData);
        if (!success) {
            if (returnData.length == 0) revert SwapFailed();
            assembly ("memory-safe") {
                revert(add(returnData, 32), mload(returnData))
            }
        }
    }

    function _safeApprove(address token, address spender, uint256 amount) private {
        (bool success, bytes memory returnData) =
            token.call(abi.encodeWithSelector(IERC20Minimal.approve.selector, spender, amount));
        if (!success || (returnData.length != 0 && !abi.decode(returnData, (bool)))) revert TokenTransferFailed();
    }

    function _safeTransfer(address token, address to, uint256 amount) private {
        (bool success, bytes memory returnData) =
            token.call(abi.encodeWithSelector(IERC20Minimal.transfer.selector, to, amount));
        if (!success || (returnData.length != 0 && !abi.decode(returnData, (bool)))) revert TokenTransferFailed();
    }
}
