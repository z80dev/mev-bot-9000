#!/bin/bash

# Emergency fund withdrawal script
# Usage: ./scripts/emergency_withdraw.sh --to <DESTINATION_ADDRESS>

PRIVATE_KEY="${PRIVATE_KEY}"
DESTINATION=""
RPC_URL="${RPC_URL:-https://eth-mainnet.g.alchemy.com/v2/${ALCHEMY_KEY}}"

# Parse arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --to)
            DESTINATION="$2"
            shift 2
            ;;
        --rpc)
            RPC_URL="$2"
            shift 2
            ;;
        *)
            echo "Unknown option: $1"
            exit 1
            ;;
    esac
done

if [ -z "$PRIVATE_KEY" ]; then
    echo "Error: PRIVATE_KEY not set"
    exit 1
fi

if [ -z "$DESTINATION" ]; then
    echo "Error: Destination address not provided"
    echo "Usage: $0 --to <DESTINATION_ADDRESS>"
    exit 1
fi

# Requires cast (foundry)
if ! command -v cast &> /dev/null; then
    echo "Error: 'cast' not found. Install foundry: https://getfoundry.sh/"
    exit 1
fi

SOURCE_ADDRESS=$(cast wallet address $PRIVATE_KEY)
echo "Emergency withdrawal from: $SOURCE_ADDRESS"
echo "Destination: $DESTINATION"

# Get balance
BALANCE=$(cast balance $SOURCE_ADDRESS --rpc-url $RPC_URL)
echo "Balance: $BALANCE"

# Calculate amount to send (balance - gas)
GAS_COST=$(cast to-wei 0.01 eth)  # Reserve 0.01 ETH for gas
AMOUNT=$(echo "$BALANCE - $GAS_COST" | cast to-wei)

if [ "$AMOUNT" -le 0 ]; then
    echo "Error: Insufficient balance for withdrawal"
    exit 1
fi

echo "Withdrawing: $(cast from-wei $AMOUNT) ETH"

# Confirm
read -p "Are you sure? This will send all funds (y/N): " confirm
if [[ $confirm != [yY] ]]; then
    echo "Cancelled"
    exit 0
fi

# Execute withdrawal
cast send \
    $DESTINATION \
    --value $AMOUNT \
    --rpc-url $RPC_URL \
    --private-key $PRIVATE_KEY \
    --gas-price 100gwei

echo "Withdrawal complete"
