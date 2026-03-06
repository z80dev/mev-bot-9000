#!/bin/bash

# Emergency script to cancel pending transactions
# Usage: ./scripts/emergency_cancel.sh <PRIVATE_KEY>

PRIVATE_KEY="${1:-$PRIVATE_KEY}"

if [ -z "$PRIVATE_KEY" ]; then
    echo "Error: Private key not provided"
    echo "Usage: $0 <PRIVATE_KEY>"
    exit 1
fi

echo "EMERGENCY: Cancelling all pending transactions..."

# Requires cast (foundry)
if ! command -v cast &> /dev/null; then
    echo "Error: 'cast' not found. Install foundry: https://getfoundry.sh/"
    exit 1
fi

# Get current nonce
CURRENT_NONCE=$(cast nonce --rpc-url https://eth-mainnet.g.alchemy.com/v2/$ALCHEMY_KEY $(cast wallet address $PRIVATE_KEY))
echo "Current nonce: $CURRENT_NONCE"

# Send 0 ETH to self with high gas price to cancel pending txs
# This will overwrite any pending transactions
cast send \
    $(cast wallet address $PRIVATE_KEY) \
    --value 0 \
    --rpc-url https://eth-mainnet.g.alchemy.com/v2/$ALCHEMY_KEY \
    --private-key $PRIVATE_KEY \
    --gas-price 500gwei \
    --nonce $CURRENT_NONCE

echo "Emergency cancellation complete"
