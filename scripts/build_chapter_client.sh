#!/bin/sh
# Build the host-native single-chapter helper and install it into bin/.
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
CARGO_BIN=${CARGO_BIN:-cargo}

cd "$ROOT/native/chapter-client"
"$CARGO_BIN" build --release --locked
mkdir -p "$ROOT/bin"
cp target/release/fanqie-chapter-client "$ROOT/bin/fanqie-chapter-client"
chmod 755 "$ROOT/bin/fanqie-chapter-client"
printf 'Built %s\n' "$ROOT/bin/fanqie-chapter-client"
