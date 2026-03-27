# macOS Setup Guide

Step-by-step guide to getting hearme working on macOS
with a global hotkey for voice-to-text dictation.

Tested on Apple Silicon (M1, M4). Intel Macs work too
but skip the Metal feature flag.

## 1. Prerequisites

Install the Xcode command-line tools if you haven't:

```sh
xcode-select --install
```

Install Rust if you haven't:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## 2. Build

Clone the repo and build with Metal acceleration:

```sh
cd hearme
cargo install --path hearme-cli --features hearme-core/whisper-metal
```

This puts the binary at `~/.cargo/bin/hearme`. Confirm
it's in your PATH:

```sh
which hearme
```

If `~/.cargo/bin` is not in your PATH, add it:

```sh
echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
```

### Alternative: manual install

If you prefer a different location:

```sh
cargo build --release --features hearme-core/whisper-metal
cp target/release/hearme /usr/local/bin/
```

## 3. Download a Whisper model

```sh
hearme model download base.en
```

This downloads to
`~/Library/Application Support/hearme/models/`.

For better accuracy at the cost of speed, use `small.en`
instead. For best quality on M4 with Metal, `medium.en`
is viable.

## 4. Verify basic functionality

Test from the terminal first before setting up hotkeys:

```sh
# Start recording
hearme

# Speak something, then stop and transcribe
hearme
```

The transcribed text should appear on stdout and in your
clipboard. Paste with Cmd+V to verify.

If you get "recorder failed to start", see the
Troubleshooting section below.

## 5. Microphone permissions

macOS requires explicit microphone access grants.
The permission attaches to **the GUI app that spawns the
process**:

- Running from Terminal.app: Terminal needs mic access
- Running from Raycast: Raycast needs mic access
- Running from a Shortcut: Shortcuts needs mic access

**Important:** macOS may not prompt automatically.
hearme uses cpal (CoreAudio), which does not always
trigger the macOS permission dialog. If no prompt
appears and recordings are silent, use ffmpeg to prime
the permission for your terminal app:

```sh
brew install ffmpeg  # if not installed
ffmpeg -f avfoundation -i ":default" -t 3 /tmp/mic-test.wav
```

This triggers the permission dialog. Grant access, then
hearme will work from that app.

**Will not work over SSH.** macOS silently denies mic
access to processes without a GUI app ancestor. There
is no error -- recordings will be silent. This also
affects tmux if the tmux server was started from SSH.
See [macOS mic permission discovery] for details.

If the dialog appeared and you granted access, verify
your app is listed in:

**System Settings > Privacy & Security > Microphone**

[macOS mic permission discovery]: ./discoveries/macos-mic-permission-silent-denial.md

## 6. Gatekeeper (unsigned binary)

Since you're building from source, macOS may quarantine
the binary. If it gets blocked:

```sh
xattr -d com.apple.quarantine $(which hearme)
```

## 7. Hotkey setup

Two options: Raycast (recommended if you already use it)
or macOS Shortcuts (no extra software).

### Option A: Raycast

1. Copy the example script to your Raycast scripts
   directory:

   ```sh
   cp scripts/hearme-raycast.sh \
     ~/path/to/raycast-scripts/hearme.sh
   chmod +x ~/path/to/raycast-scripts/hearme.sh
   ```

   The default Raycast script directory is wherever you
   configured it in Raycast > Settings > Extensions >
   Script Commands > Add Directories.

2. Open Raycast, search for "Hearme".

3. Press the hotkey icon (or right-click > Configure
   Hotkey) and assign your preferred key combination
   (e.g., Cmd+Shift+V).

4. Test: press the hotkey once (recording starts, you'll
   get a notification), speak, press again (transcription
   runs, text lands on clipboard).

An example Raycast script is included in the repo at
`scripts/hearme-raycast.sh`.

### Option B: macOS Shortcuts

1. Open Shortcuts.app.

2. Create a new shortcut. Name it "Hearme".

3. Add a **Run Shell Script** action.

4. Set the shell to `/bin/bash` and enter:

   ```
   /Users/yourname/.cargo/bin/hearme
   ```

   Use the absolute path — Shortcuts does not load your
   shell profile, so `~/.cargo/bin` is not in PATH.

5. Close the shortcut editor.

6. Right-click the shortcut > **Add Keyboard Shortcut**
   and assign your preferred key combination.

7. Test the same way as above.

**Note:** macOS Shortcuts runs the shell script and waits
for it to complete. The first invocation (start recording)
returns almost instantly. The second invocation (stop +
transcribe) takes a few seconds depending on recording
length and model size. You'll get a notification when
transcription is complete.

## 8. Optional: LLM text correction

If you have Ollama installed, hearme will automatically
detect it and use it to clean up transcription output
(fix punctuation, capitalization, obvious misheard
words).

```sh
brew install ollama
ollama pull llama3.2:3b
ollama serve
```

If you don't have a local LLM, hearme works fine without
it — you just get raw Whisper output. Use `--raw` to
skip the detection probe entirely (saves ~0.5s per
transcription).

## 9. Configuration (optional)

Create a config file to customize defaults:

```sh
mkdir -p ~/Library/Application\ Support/hearme
cat > ~/Library/Application\ Support/hearme/config.toml << 'EOF'
[transcribe]
model = "base.en"
gpu = "metal"

[clipboard]
enabled = true

[notifications]
enabled = true
EOF
```

## Troubleshooting

### "recorder failed to start (check audio device)"

The daemon spawned but cpal could not open the input
device. Causes:

- Microphone permission not granted. Check System
  Settings > Privacy & Security > Microphone.
- No input device available. Check System Settings >
  Sound > Input.

### Recording is silent (WAV file has correct duration but no audio)

macOS is silently denying mic access. This is the most
common setup issue. CoreAudio delivers zero samples
instead of returning an error.

Causes:
- Your terminal/app is not in the Microphone permission
  list. Use `ffmpeg -f avfoundation -i ":default" -t 3
  /tmp/test.wav` to trigger the permission prompt.
- You are running over SSH. Mic access requires a GUI
  app ancestor. SSH will never work.
- You are running in tmux where the tmux server was
  started from SSH. Kill the server (`tmux kill-server`)
  and restart it from a GUI terminal.

See the [macOS mic permission discovery] for a full
explanation.

### Transcription is slow

- Make sure you built with `--features
  hearme-core/whisper-metal`. Without Metal, Whisper
  runs on CPU only.
- Use a smaller model. `base.en` is the best
  speed/quality tradeoff for dictation. `tiny.en` is
  faster but less accurate.

### Clipboard is empty after transcription

- On macOS, arboard writes directly to NSPasteboard.
  This should persist after hearme exits. If the
  clipboard is empty, check that the transcription
  actually produced output (run without `--quiet` to
  see stdout).

### Hotkey doesn't work

- Raycast: make sure the script is executable
  (`chmod +x`) and in a directory Raycast watches.
- Shortcuts: make sure you used an absolute path to the
  hearme binary. Shortcuts does not source your shell
  profile.
- Both: make sure the hosting app has microphone
  permission.

### "not currently recording" on second press

The daemon may have exited between presses. Check:

```sh
hearme status
```

If it says "not recording" or "stale state cleared", the
daemon died. Run `hearme -v` to see debug output, or
check that the audio device is working.

## BlackHole / virtual audio devices

You do **not** need BlackHole or similar virtual audio
routing tools. hearme records from your default input
device (microphone) via CoreAudio. BlackHole is only
useful if you want to capture system audio from another
application, which is a different use case.
