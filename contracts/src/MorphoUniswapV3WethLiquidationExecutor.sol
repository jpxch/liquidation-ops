// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {IERC20Minimal} from "./interfaces/IERC20Minimal.sol";
import {IMorpho, MarketParams} from "./interfaces/IMorpho.sol";
import {IMorphoLiquidateCallback} from "./interfaces/IMorphoCallbacks.sol";
import {IUniswapV3SwapRouterMinimal} from "./interfaces/IUniswapV3SwapRouterMinimal.sol";

contract MorphoUniswapV3WethLiquidationExecutor is IMorphoLiquidateCallback {
    error DeadlineExpired();
    error InvalidAddress();
    error InvalidExecutionInput();
    error NotOperator();
    error OnlyMorpho();
    error NoActiveExecution();
    error NoCollateralSeized();
    error UnsupportedLoanToken(address loanToken);
    error UnsupportedCollateralToken(address collateralToken);
    error InsufficientRepayAssets(uint256 amountOut, uint256 repaidAssets);
    error ProfitTooLow(uint256 profitAssets, uint256 minProfitAssets);
    error TokenTransferFailed();

    struct ExecuteParams {
        MarketParams marketParams;
        address borrower;
        uint256 seizedAssets;
        uint256 repaidShares;
        uint256 minAmountOut;
        uint256 minProfitAssets;
        uint256 deadline;
    }

    struct CallbackData {
        address collateralToken;
        uint24 poolFee;
        uint256 minAmountOut;
        uint256 deadline;
        uint256 collateralBalanceBefore;
    }

    event OperatorWalletUpdated(address indexed oldWallet, address indexed newWallet);
    event CollateralRouteUpdated(address indexed collateralToken, uint24 fee, bool enabled);
    event LiquidationExecuted(
        address indexed borrower,
        address indexed collateralToken,
        uint256 seizedAssets,
        uint256 repaidAssets,
        uint256 profitAssets
    );

    IMorpho public immutable morpho;
    IUniswapV3SwapRouterMinimal public immutable swapRouter;
    address public immutable weth;
    address public operatorWallet;

    mapping(address => uint24) public collateralPoolFee;
    mapping(address => bool) public collateralEnabled;

    bool private activeLiquidation;

    constructor(
        IMorpho morpho_,
        IUniswapV3SwapRouterMinimal swapRouter_,
        address weth_,
        address operatorWallet_
    ) {
        if (
            address(morpho_) == address(0) || address(swapRouter_) == address(0) || weth_ == address(0)
                || operatorWallet_ == address(0)
        ) revert InvalidAddress();

        morpho = morpho_;
        swapRouter = swapRouter_;
        weth = weth_;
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

    function setCollateralRoute(address collateralToken, uint24 fee, bool enabled) external onlyOperator {
        if (collateralToken == address(0)) revert InvalidAddress();

        collateralPoolFee[collateralToken] = fee;
        collateralEnabled[collateralToken] = enabled;

        emit CollateralRouteUpdated(collateralToken, fee, enabled);
    }

    function execute(ExecuteParams calldata params)
        external
        onlyOperator
        returns (uint256 seizedAssets, uint256 repaidAssets, uint256 profitAssets)
    {
        _validate(params);

        IERC20Minimal collateralToken = IERC20Minimal(params.marketParams.collateralToken);
        IERC20Minimal wethToken = IERC20Minimal(weth);
        uint256 collateralBalanceBefore = collateralToken.balanceOf(address(this));
        uint256 wethBalanceBefore = wethToken.balanceOf(address(this));

        CallbackData memory callbackData = CallbackData({
            collateralToken: params.marketParams.collateralToken,
            poolFee: collateralPoolFee[params.marketParams.collateralToken],
            minAmountOut: params.minAmountOut,
            deadline: params.deadline,
            collateralBalanceBefore: collateralBalanceBefore
        });

        activeLiquidation = true;
        (seizedAssets, repaidAssets) = morpho.liquidate(
            params.marketParams,
            params.borrower,
            params.seizedAssets,
            params.repaidShares,
            abi.encode(callbackData)
        );
        activeLiquidation = false;

        uint256 wethBalanceAfter = wethToken.balanceOf(address(this));
        if (wethBalanceAfter > wethBalanceBefore) {
            profitAssets = wethBalanceAfter - wethBalanceBefore;
        }

        if (profitAssets < params.minProfitAssets) revert ProfitTooLow(profitAssets, params.minProfitAssets);

        if (profitAssets > 0) {
            _safeTransfer(weth, operatorWallet, profitAssets);
        }

        emit LiquidationExecuted(
            params.borrower,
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

        uint256 collateralBalance = collateralToken.balanceOf(address(this));
        if (collateralBalance <= callbackData.collateralBalanceBefore) revert NoCollateralSeized();

        uint256 collateralToSwap = collateralBalance - callbackData.collateralBalanceBefore;

        _safeApprove(callbackData.collateralToken, address(swapRouter), 0);
        _safeApprove(callbackData.collateralToken, address(swapRouter), collateralToSwap);

        uint256 amountOut = swapRouter.exactInputSingle(
            IUniswapV3SwapRouterMinimal.ExactInputSingleParams({
                tokenIn: callbackData.collateralToken,
                tokenOut: weth,
                fee: callbackData.poolFee,
                recipient: address(this),
                deadline: callbackData.deadline,
                amountIn: collateralToSwap,
                amountOutMinimum: callbackData.minAmountOut,
                sqrtPriceLimitX96: 0
            })
        );

        _safeApprove(callbackData.collateralToken, address(swapRouter), 0);

        if (amountOut < repaidAssets) revert InsufficientRepayAssets(amountOut, repaidAssets);

        _safeApprove(weth, address(morpho), 0);
        _safeApprove(weth, address(morpho), repaidAssets);
    }

    function _validate(ExecuteParams calldata params) private view {
        if (params.deadline != 0 && block.timestamp > params.deadline) revert DeadlineExpired();
        if (params.borrower == address(0)) revert InvalidAddress();
        if (params.marketParams.loanToken != weth) revert UnsupportedLoanToken(params.marketParams.loanToken);
        if (!collateralEnabled[params.marketParams.collateralToken]) {
            revert UnsupportedCollateralToken(params.marketParams.collateralToken);
        }
        if ((params.seizedAssets == 0) == (params.repaidShares == 0)) revert InvalidExecutionInput();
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
