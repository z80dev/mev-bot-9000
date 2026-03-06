#!/bin/bash
set -e

echo "Building MEV Bot..."

# Check Rust installation
if ! command -v rustc &> /dev/null; then
    echo "Error: Rust is not installed"
    echo "Install from https://rustup.rs/"
    exit 1
fi

# Install dependencies if needed
if [ ! -d "target" ]; then
    echo "Installing dependencies..."
    cargo fetch
fi

# Build release binary
echo "Building release binary..."
cargo build --release

echo "Build complete: target/release/mev-bot"
echo ""
echo "Next steps:"
echo "1. Copy .env.example to .env and configure"
echo "2. Edit config/bot.toml with your settings"
echo "3. Run with: ./target/release/mev-bot --config config/bot.toml --dry-run"
