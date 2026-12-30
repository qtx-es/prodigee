#!/bin/sh
# Writes the demo songs in songs/, for the site. They are not in the repository. It needs ffmpeg.
set -eu
cd "$(dirname "$0")"
mkdir -p songs
cargo build --release --manifest-path ../Cargo.toml -p prodigee
for song in continue armadillo neon lightning snow cure cum; do
    ../target/release/prodigee --render-demo "songs/$song.flac" "$song"
    ffmpeg -nostdin -v error -y -i "songs/$song.flac" -c:a libmp3lame -b:a 160k -map_metadata -1 "songs/$song.mp3"
    rm "songs/$song.flac"
done
