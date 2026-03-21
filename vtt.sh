#!/bin/bash

WHISPER_CPP="$HOME/.apps/whisper.cpp"
MODEL="$WHISPER_CPP/models/ggml-base.en.bin"
RECORDING_DIR="$HOME/Documents/voice-recordings"  # or wherever you want
STATE_FILE="/tmp/voice-recording.state"

# Create recordings directory if it doesn't exist
mkdir -p "$RECORDING_DIR"

# Check if we're currently recording
if [ -f "$STATE_FILE" ]; then
    # Stop recording
    read PID TIMESTAMP < "$STATE_FILE"
    kill $PID 2>/dev/null
    
    # Close the "Recording started" notification
    notify-send -t 1 "Voice Input" "Processing audio..."
    
    # Generate filename with timestamp
    RECORDING="$RECORDING_DIR/voice-${TIMESTAMP}.wav"
    
    # Move temp file to permanent location
    mv /tmp/voice-recording-temp.wav "$RECORDING"
    rm "$STATE_FILE"
    
    # Transcribe with whisper.cpp
    TEXT=$("$WHISPER_CPP/build/bin/whisper-cli" -m "$MODEL" -f "$RECORDING" -nt -np 2>&1 | grep -v "whisper_" | grep -v "^$" | sed 's/\[.*\]//g' | tr -d '\n' | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
    
    if [ -n "$TEXT" ]; then
        echo -n "$TEXT" | tee >(wl-copy) | cliphist store
        notify-send "Voice Input" "Copied to clipboard: ${TEXT:0:50}..."
    else
        notify-send "Voice Input" "No speech detected"
    fi
else
    # Start recording
    TIMESTAMP=$(date +%Y%m%d-%H%M%S)
    
    # Send persistent notification (stays until replaced)
    notify-send -t 0 "Voice Input" "🔴 Recording in progress..." &
    
    # Record from default microphone to temp file
    pw-record --target $(pactl get-default-source) /tmp/voice-recording-temp.wav &
    
    # Save PID and timestamp to state file
    echo "$! $TIMESTAMP" > "$STATE_FILE"
fi
