#!/bin/sh
# Publishes the site at prodigee.qtx.es. Usage: ./deploy.sh [--dry-run]. The songs come from songs.sh.
# WEB, the rsync destination, comes from ~/.config/prodigee/deploy.env.
set -eu
cd "$(dirname "$0")"
. "$HOME/.config/prodigee/deploy.env"
: "${WEB:?}"
[ -f songs/continue.mp3 ] || { echo "The songs are missing: run ./songs.sh first" >&2; exit 1; }
./build-changelog.py
./build-modules.py
rsync -rltvz --delete --chmod=D755,F644 "$@" --exclude '*.sh' --exclude '*.py' --exclude 'apache.conf' --exclude '.well-known' ./ "$WEB"
