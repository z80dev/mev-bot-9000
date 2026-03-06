#!/bin/bash
set -e

CONFIG_FILE="${1:-config/bot.toml}"
DRY_RUN="${2:---dry-run}"

echo "Starting MEV Bot..."
echo "Config: $CONFIG_FILE"
echo "Mode: $DRY_RUN"

# Check if binary exists
if [ ! -f "target/release/mev-bot" ]; then
    echo "Binary not found. Building first..."
    ./scripts/build.sh
fi

# Load environment variables
if [ -f ".env" ]; then
    echo "Loading environment from .env"
    export $(cat .env | grep -v '^#' | xargs)
fi

# Run the bot
RUST_LOG=info ./target/release/mev-bot --config "$CONFIG_FILE" $DRY_RUN
