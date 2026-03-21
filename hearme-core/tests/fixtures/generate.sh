#!/usr/bin/env bash
#
# Generate synthetic speech fixtures for transcription tests.
# Requires: espeak-ng
#
# Usage: ./generate.sh
#
# Each fixture is a .wav/.txt pair. The .txt contains the
# reference text that the transcription should match.
#
# Synthetic speech is harder for whisper than natural speech,
# so WER thresholds (.wer files) are more lenient than you
# would use for real recordings. Replace the generated WAVs
# with real recordings for tighter quality gates.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if ! command -v espeak-ng &>/dev/null; then
    echo "error: espeak-ng not found" >&2
    echo "  arch: sudo pacman -S espeak-ng" >&2
    echo "  debian/ubuntu: sudo apt install espeak-ng" >&2
    echo "  macos: brew install espeak-ng" >&2
    exit 1
fi

generate() {
    local name="$1"
    local text="$2"
    local wer="${3:-}"

    echo "  ${name}"
    printf '%s' "${text}" > "${SCRIPT_DIR}/${name}.txt"
    espeak-ng -v en-us -s 140 -w "${SCRIPT_DIR}/${name}.wav" "${text}"

    if [[ -n "${wer}" ]]; then
        printf '%s' "${wer}" > "${SCRIPT_DIR}/${name}.wer"
    fi
}

echo "generating fixtures..."

# Simple clear sentence (default 0.30 threshold)
generate "simple" \
    "The quick brown fox jumps over the lazy dog"

# Longer passage (slightly higher threshold for length)
generate "passage" \
    "Software engineering is the systematic application of engineering approaches to the development of software" \
    "0.35"

# Sentence with numbers spelled out
# Whisper may still render digits, so give it room
generate "numbers" \
    "There are seven items on the list and each one costs about three dollars" \
    "0.45"

echo ""
echo "done. fixtures written to ${SCRIPT_DIR}/"
echo "run tests with:"
echo "  cargo test -p hearme-core --test transcription -- --ignored"
