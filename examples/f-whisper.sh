#!/usr/bin/env bash
# Transcribe a recording, then read the transcript in the selected voice.
set -euo pipefail
input=${1:?usage: f-whisper.sh recording.wav [f-audio options]}
shift
f-whisper transcribe "$input" | f-audio say "$@"
