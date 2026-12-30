#!/bin/sh
# Packs the last commit for Linux in OUT (dist/ by default). It needs docker.
# CACHE keeps what is compiled, so that the next time is shorter.
set -eu
cd "$(dirname "$0")/../.."
OUT="$(realpath -m "${OUT:-dist}")"
CACHE="$(realpath -m "${CACHE:-target/release-linux}")"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' crates/prodigee/Cargo.toml)"
NAME="prodigee-$VERSION-linux-x86_64"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT" "$CACHE/target" "$CACHE/registry" "$WORK/src" "$WORK/$NAME/bin" "$WORK/$NAME/share/prodigee" "$WORK/$NAME/share/applications" "$WORK/$NAME/share/icons/hicolor/scalable/apps"
git archive HEAD | tar -x -C "$WORK/src"
docker build -q -t prodigee-release tools/release >/dev/null
docker run --rm -v "$WORK/src:/build:ro" -v "$CACHE/target:/target" -v "$CACHE/registry:/root/.cargo/registry" -e CARGO_TARGET_DIR=/target \
    prodigee-release sh -c "cargo build --release --locked -p prodigee && strip -o /target/prodigee /target/release/prodigee && chown -R $(id -u):$(id -g) /target /root/.cargo/registry"
cp "$CACHE/target/prodigee" "$WORK/$NAME/bin/"
cp -r "$WORK/src/library" "$WORK/$NAME/share/prodigee/"
cp "$WORK/src/LICENSE-MIT" "$WORK/src/LICENSE-APACHE" "$WORK/src/tools/release/README.txt" "$WORK/$NAME/"
cp "$WORK/src/tools/release/prodigee.desktop" "$WORK/$NAME/share/applications/"
cp "$WORK/src/www/favicon.svg" "$WORK/$NAME/share/icons/hicolor/scalable/apps/prodigee.svg"
tar -C "$WORK" --sort=name --owner=0 --group=0 -czf "$OUT/$NAME.tar.gz" "$NAME"
(cd "$OUT" && sha256sum "$NAME.tar.gz" > "$NAME.tar.gz.sha256")
ls -la "$OUT/$NAME.tar.gz"
