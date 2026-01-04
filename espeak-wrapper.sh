#!/bin/bash

# espeak-ng compatible wrapper for Piper TTS in ACT (UnixTTSPlugin)
# With symlink resolution, cd to dir, and relative paths for Wine compatibility

LOG_FILE="$HOME/piper-act-tts.log"
exec 1> >(tee -a "$LOG_FILE")
exec 2> >(tee -a "$LOG_FILE" >&2)

echo "========================================" >&2
echo "Piper ACT Wrapper called at $(date)" >&2
echo "Full command: $0 $*" >&2

# Piper settings
MODEL="en_US-lessac-medium"
PIPER_DIR="$HOME/tools/piper"  # Native path
PIPER_BIN="$PIPER_DIR/piper"

# Resolve symlinks (key for Bazzite /home -> /var/home)
MODEL_PATH=$(realpath "$PIPER_DIR/${MODEL}.onnx" 2>/dev/null)
CONFIG_PATH=$(realpath "$PIPER_DIR/${MODEL}.onnx.json" 2>/dev/null)

echo "Resolved model path: $MODEL_PATH" >&2
echo "Resolved config path: $CONFIG_PATH" >&2
echo "Model exists: $([ -f "$MODEL_PATH" ] && echo YES || echo NO)" >&2
echo "Config exists: $([ -f "$CONFIG_PATH" ] && echo YES || echo NO)" >&2

# Log file details
if [ -f "$MODEL_PATH" ]; then
  echo "Model file stat:" >&2
  stat "$MODEL_PATH" >&2
else
  echo "Model not accessible!" >&2
fi

# Change to Piper dir to use relative paths (bypasses potential sandbox issues)
cd "$PIPER_DIR" 2>/dev/null
if [ $? -ne 0 ]; then
  echo "ERROR: Failed to cd to $PIPER_DIR - sandbox or permission issue?" >&2
  exit 1
fi
echo "Current working dir: $(pwd)" >&2

# Use relative paths now that we're in the dir
REL_MODEL_PATH="./${MODEL}.onnx"
REL_CONFIG_PATH="./${MODEL}.onnx.json"

# Defaults
DEFAULT_SPEED=160
LENGTH_SCALE=1.0
SENTENCE_SILENCE=0.2
DEFAULT_VOLUME=65536

# Parse options
AMP=100
GAP=10
PITCH=50
SPEED=$DEFAULT_SPEED

while getopts ":a:g:p:s:v:" opt; do
  case $opt in
    a) AMP=$OPTARG ;;
    g) GAP=$OPTARG ;;
    p) PITCH=$OPTARG ;;
    s) SPEED=$OPTARG ;;
    v) VOICE=$OPTARG ;;
    \?) echo "Ignored unknown option: -$OPTARG" >&2 ;;
  esac
done
shift $((OPTIND - 1))

TEXT="$*"

echo "Parsed options:" >&2
echo "  Amplitude (-a): $AMP" >&2
echo "  Word gap (-g): $GAP ms" >&2
echo "  Pitch (-p): $PITCH (ignored)" >&2
echo "  Speed (-s): $SPEED wpm" >&2
echo "  Voice (-v): ${VOICE:-not specified}" >&2
echo "  Text to speak: '$TEXT'" >&2

if [ -z "$TEXT" ]; then
  echo "No text provided. Exiting." >&2
  exit 0
fi

# Calculations
LENGTH_SCALE=$(awk "BEGIN {printf \"%.3f\", $DEFAULT_SPEED / $SPEED}" 2>/dev/null || echo "1.0")
SENTENCE_SILENCE=$(awk "BEGIN {printf \"%.3f\", $GAP / 1000}" 2>/dev/null || echo "0.2")
VOLUME=$(awk "BEGIN {v = int(($AMP / 100.0) * $DEFAULT_VOLUME); if (v > $DEFAULT_VOLUME) v = $DEFAULT_VOLUME; print v}" 2>/dev/null || echo "$DEFAULT_VOLUME")

echo "Calculated params: length_scale=$LENGTH_SCALE, silence=$SENTENCE_SILENCE, volume=$VOLUME" >&2

# Kill overlaps
pkill -x piper 2>/dev/null
pkill -x paplay 2>/dev/null
echo "Killed previous processes" >&2

# Piper opts with relative paths
PIPER_OPTS="--model $REL_MODEL_PATH --config $REL_CONFIG_PATH --output_raw --length_scale $LENGTH_SCALE --sentence_silence $SENTENCE_SILENCE"

echo "Running Piper from $(pwd):" >&2
echo "  echo \"$TEXT\" | ./piper $PIPER_OPTS" >&2

# Execute synthesis and check
SYNTH_OUTPUT=$(echo "$TEXT" | ./piper $PIPER_OPTS 2>&1)
if [ $? -eq 0 ]; then
  echo "Piper synthesis succeeded" >&2
  echo "$TEXT" | ./piper $PIPER_OPTS | paplay --raw --rate=22050 --format=s16le --channels=1 --volume="$VOLUME" 2>>"$LOG_FILE" &
  echo "Playback started with PID $!" >&2
else
  echo "ERROR: Piper synthesis failed! Output: $SYNTH_OUTPUT" >&2
  exit 1
fi

echo "Wrapper finished" >&2
echo "========================================" >&2
