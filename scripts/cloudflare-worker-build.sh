#!/bin/sh
set -eu

export PATH="$HOME/.cargo/bin:${PATH:-}"

if ! command -v rustup >/dev/null 2>&1; then
  if ! command -v curl >/dev/null 2>&1; then
    printf '%s\n' "curl is required to install Rust" >&2
    exit 127
  fi

  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  export PATH="$HOME/.cargo/bin:${PATH:-}"
fi

rustup target add wasm32-unknown-unknown

if ! command -v worker-build >/dev/null 2>&1; then
  cargo install worker-build --locked --version '^0.9'
  export PATH="$HOME/.cargo/bin:${PATH:-}"
fi

worker-build --release
