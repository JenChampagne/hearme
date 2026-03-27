# hearme Guide

hearme is a local voice-to-text tool for developers. It
records audio from your microphone, transcribes it with
Whisper (via whisper.cpp), optionally corrects the output
with a local LLM, and copies the result to your clipboard.

It replaces the earlier `vtt.sh` shell script with a
cross-platform Rust implementation that adds model
management, configurable retention, LLM correction,
GPU acceleration, and proper state management.

Written against hearme v0.1.0, Rust edition 2021.

## Prerequisites

### All Platforms

- Rust toolchain (stable). Install via [rustup].
- A working microphone.
- A Whisper model. hearme downloads these for you (see
  [Installing](#installing)).

### Linux

Build dependencies for whisper.cpp (pulled in by
`whisper-rs`):

```sh
# Arch
sudo pacman -S base-devel cmake

# Debian/Ubuntu
sudo apt install build-essential cmake
```

For clipboard support, install one of:

```sh
# Wayland (Hyprland, sway, GNOME Wayland, etc.)
sudo pacman -S wl-clipboard    # Arch
sudo apt install wl-clipboard   # Debian/Ubuntu

# X11 (i3 on Xorg, or Xwayland fallback)
sudo pacman -S xclip            # Arch
sudo apt install xclip           # Debian/Ubuntu
```

hearme falls back to the `arboard` library if neither
`wl-copy` nor `xclip` is found, but the external tools
handle clipboard persistence better. Prefer them.

### macOS

Xcode command-line tools provide the C toolchain:

```sh
xcode-select --install
```

No extra clipboard or notification tools needed. hearme
uses `arboard` for clipboard and `notify-rust` for
notifications natively.

### Windows

A C/C++ toolchain is required for whisper.cpp. Install
the [Visual Studio Build Tools][vs-build-tools] with the
"Desktop development with C++" workload, or use MSYS2.

## Building

```sh
git clone <repo-url> && cd vtt
cargo build --release
```

The binary lands at `target/release/hearme`.

### Feature Flags

The default build includes CPU-based Whisper inference.
For GPU acceleration, enable the relevant feature:

```sh
# macOS Metal (Apple Silicon)
cargo build --release --features hearme-core/whisper-metal

# Vulkan (Linux/Windows with compatible GPU)
cargo build --release --features hearme-core/whisper-vulkan
```

CUDA is selected at runtime via the config file or
`--gpu cuda` flag. It does not require a separate feature
flag, but does require CUDA libraries installed on the
system.

### Build Gotchas

- whisper-rs compiles whisper.cpp from source via
  `whisper-rs-sys`. This adds significant time to the
  first build (several minutes). Subsequent builds are
  incremental.
- On Linux, if cmake is missing, you get a cryptic
  `whisper-rs-sys` build failure. Install cmake first.

## Installing

After building, copy the binary somewhere on your PATH:

```sh
cp target/release/hearme ~/.local/bin/
```

Then download a Whisper model:

```sh
hearme model download base.en
```

This downloads the 142 MB `base.en` model from Hugging
Face to `~/.local/share/hearme/models/`. The `base.en`
model is the default and a good balance of speed and
accuracy for English.

To see all available models:

```sh
hearme model list
```

Models range from `tiny` (75 MB, fastest, least accurate)
to `large-v3` (2.9 GB, slowest, most accurate).

Verify your setup:

```sh
hearme setup
```

This shows your config path, model status, detected LLM
backends, and directory locations.

## Quick Start

```sh
# Start recording
hearme

# Stop recording, transcribe, copy to clipboard
hearme
```

That is the toggle flow. Run `hearme` once to start
recording; run it again to stop, transcribe, and copy
the result.

The transcription prints to stdout and is copied to your
clipboard automatically. A desktop notification confirms
the result.

## Commands and Options

### Subcommands

| Command | Description |
|---------|-------------|
| *(none)* | Toggle: start if idle, stop and process if recording |
| `record` | Start recording (errors if already active) |
| `stop` | Stop recording and process |
| `status` | Show recording state, PID, elapsed time, file path |
| `model list` | List available models with download status |
| `model download <name>` | Download a model from Hugging Face |
| `setup` | Show config, model status, and directory paths |

### Global Options

| Flag | Description |
|------|-------------|
| `-m, --model <name>` | Override the configured Whisper model |
| `--raw` | Skip LLM correction, output raw transcription |
| `-x, --context <name>` | Use a named correction context (e.g., `technical`) |
| `--no-clipboard` | Do not copy result to clipboard |
| `-q, --quiet` | Suppress stdout and notifications |
| `-v, --verbose` | Show Whisper engine logs |

### Examples

```sh
# Use a larger model for better accuracy
hearme --model small.en

# Transcribe without LLM correction
hearme --raw

# Use technical context for code-heavy dictation
hearme --context technical

# Check what is happening
hearme status
```

## Configuration

hearme reads `~/.config/hearme/config.toml` (or
`$XDG_CONFIG_HOME/hearme/config.toml`). All fields are
optional and fall back to sensible defaults.

```toml
[transcribe]
engine = "whisper"        # Only supported engine
model = "base.en"         # Model name or absolute path
gpu = "auto"              # auto | cpu | cuda | metal | vulkan

[recordings]
# directory = "/path/to/override"   # Default: ~/.cache/hearme/recordings
keep = "7d"               # Duration (7d, 24h, 30m) or count (50)

[clipboard]
enabled = true

[notifications]
enabled = true

[correct]
# api_url = "http://localhost:11434"  # Auto-detected
# model = "llama3"                    # LLM model name
default_context = "general"

[correct.contexts.general]
prompt = "Fix transcription errors, punctuation, and capitalization. Output only the corrected text."

[correct.contexts.technical]
prompt = "Fix transcription errors in technical/programming content. Preserve code terms, variable names, and technical jargon. Output only the corrected text."
```

### LLM Correction

hearme auto-detects local LLM backends:

1. **Ollama** at `http://localhost:11434`
2. **LM Studio** at `http://localhost:1234`

If neither is running, correction is silently skipped and
raw transcription is used. No configuration needed for
the common case.

To use a custom endpoint, set `correct.api_url` in your
config. The endpoint must support the OpenAI-compatible
chat completions API (`/v1/chat/completions`).

Custom contexts let you tailor correction for different
use cases. Define them under `[correct.contexts.<name>]`
and select with `-x <name>`.

### Directory Locations

| Purpose | Linux | macOS |
|---------|-------|-------|
| Config | `~/.config/hearme/` | `~/Library/Application Support/hearme/` |
| Models | `~/.local/share/hearme/models/` | `~/Library/Application Support/hearme/models/` |
| Recordings | `~/.cache/hearme/recordings/` | `~/Library/Caches/hearme/recordings/` |
| State | `$XDG_RUNTIME_DIR/hearme/` | temp dir |

## Desktop Integration

hearme is designed to be bound to a hotkey. One press
starts recording, a second press stops and transcribes.
This works with any window manager or desktop environment
that can bind keys to shell commands.

### Hyprland

Add to `~/.config/hypr/hyprland.conf`:

```
bind = $mainMod, V, exec, hearme
```

Or with a submap for dedicated record/stop keys:

```
bind = $mainMod, V, exec, hearme
bind = $mainMod SHIFT, V, exec, hearme stop
```

Hyprland runs on Wayland natively. Clipboard uses
`wl-copy`, which persists correctly after hearme exits.

### i3 / i3-gaps

Add to `~/.config/i3/config`:

```
bindsym $mod+v exec --no-startup-id hearme
```

The `--no-startup-id` flag prevents i3 from showing a
loading cursor while hearme runs in the background.

**Clipboard note:** If you run i3 on Xorg, clipboard
uses `xclip`. If you run i3 under Xwayland (e.g., via
sway), `wl-copy` is preferred but `xclip` still works
through the Xwayland compatibility layer.

### sway

Add to `~/.config/sway/config`:

```
bindsym $mod+v exec hearme
```

sway is Wayland-native, so clipboard behavior matches
Hyprland.

### GNOME / KDE / Other DEs

Use your desktop's keyboard shortcut settings to bind a
key to the command `hearme`. The process is
DE-specific but the command is always the same.

### macOS

Use [Raycast], macOS Shortcuts, or a tool like [skhd]
to bind a hotkey to `hearme`. An example Raycast Script
Command is included at `scripts/hearme-raycast.sh`.

For a complete walkthrough including build, permissions,
and hotkey setup, see the [macOS setup guide].

[macOS setup guide]: ./docs/macos-setup.md
[Raycast]: https://www.raycast.com

### Clipboard Persistence

On Wayland, clipboard contents are tied to the process
that set them. When that process exits, the clipboard
empties. hearme handles this by using `wl-copy`, which
forks into the background and keeps the clipboard alive.

On X11, `xclip` handles persistence the same way.

The `arboard` fallback does not persist after hearme
exits on some Wayland compositors. If you find your
clipboard emptying, install `wl-clipboard`.

## Feature Parity

Comparison between the original `vtt.sh` script and
hearme, with platform support status.

**Status key:**
done = implemented and working,
partial = implemented with caveats,
not yet = planned but not implemented,
n/a = not applicable to that platform.

### Core Features

| Feature | vtt.sh | hearme |
|---------|--------|--------|
| Toggle record/stop | done | done |
| Explicit record/stop subcommands | n/a | done |
| Status command | n/a | done |
| Background daemon architecture | done (pw-record) | done (cpal) |
| Stale state detection | no | done |
| Whisper transcription | done | done |
| LLM text correction | no | done |
| Configurable correction contexts | no | done |
| Desktop notifications | done | done |
| Clipboard integration | done | done |
| Model management (list/download) | no | done |
| GPU acceleration modes | no | done |
| Config file | no | done |
| Recording retention policies | no | done |
| Setup wizard | no | done |
| Logging / verbose mode | no | done |
| Resampling to 16 kHz | implicit (pw-record) | done (linear interp) |

### Platform Support

| Feature | Linux Hyprland | Linux i3 (Xorg) | Linux i3 (sway) | macOS | Windows |
|---------|---------------|-----------------|-----------------|-------|---------|
| Audio recording | done | done | done | done | done |
| Whisper transcription | done | done | done | done | done |
| Clipboard (native tool) | done (wl-copy) | done (xclip) | done (wl-copy) | n/a | n/a |
| Clipboard (arboard) | done | done | done | done | done |
| Notifications | done | done | done | done | done |
| Daemon spawn (process groups) | done | done | done | done | partial |
| Process signaling (SIGTERM) | done | done | done | done | not yet |
| Stale PID detection | done | done | done | done | partial |
| GPU: auto/cpu | done | done | done | done | done |
| GPU: Metal | n/a | n/a | n/a | done | n/a |
| GPU: Vulkan | done | done | done | done | done |
| GPU: CUDA | done | done | done | n/a | done |
| Hotkey binding | done | done | done | done | not yet |

### Platform Detail

**Linux Hyprland** is the primary development platform.
All features are tested here first.

**Linux i3 (Xorg)** works fully. Clipboard uses `xclip`
instead of `wl-copy`. Notifications use the same
freedesktop DBus interface.

**Linux i3 (sway)** behaves like Hyprland since sway
is Wayland-native. Clipboard uses `wl-copy`.

**macOS** builds and runs. Audio, transcription, and
clipboard work. Daemon spawning uses Unix process groups
(same as Linux). Metal acceleration available with the
`whisper-metal` feature flag. Hotkey binding works via
Raycast Script Commands or macOS Shortcuts. See the
[macOS setup guide] for details.

**Windows** builds and runs for core functionality
(audio, transcription, clipboard via arboard). Process
management is limited: no SIGTERM support, stale PID
detection always reports the process as alive, and
daemon spawning does not use process groups. No native
hotkey binding mechanism. These gaps make Windows
functional but not production-ready.

## Platform Notes

### Linux

- PipeWire, PulseAudio, and ALSA are all supported
  through cpal's ALSA backend. If your audio setup
  works with other applications, it works with hearme.
- Notification display depends on a running notification
  daemon (dunst, mako, swaync, etc.). Most desktop
  environments provide one. Standalone window managers
  like i3 require you to install one separately.
- Recordings default to `~/.cache/hearme/recordings/`.
  The cache directory is appropriate since recordings
  are ephemeral by default (retained for 7 days).

### macOS

- Build with `--features hearme-core/whisper-metal` on
  Apple Silicon for significantly faster transcription.
- The `arboard` clipboard backend works natively without
  extra tools.
- Notifications use the macOS notification center.
- Microphone permission must be granted to whichever app
  launches hearme (Terminal, Raycast, Shortcuts, etc.).
- See the [macOS setup guide] for a full walkthrough.

### Windows

- Process management is the main gap. Stopping a
  recording sends no signal; the daemon may not shut
  down cleanly.
- Clipboard works via arboard (Win32 clipboard API).
- Notifications use Windows toast notifications.
- Consider Windows support experimental until process
  signaling is implemented.

## Limitations

- **English only.** The language is hardcoded to `en`.
  Other languages are not supported yet.
- **No streaming transcription.** The full recording
  must complete before transcription starts. There is
  no real-time / incremental output.
- **No hotkey daemon.** hearme does not register global
  hotkeys itself. You bind it in your window manager or
  with a third-party tool.
- **No audio format conversion.** Input must come from
  a live microphone via cpal. You cannot transcribe an
  existing audio file directly (though the core library
  API supports it).
- **Windows process management.** No SIGTERM, no stale
  PID detection, no process groups. Functional but
  fragile.
- **Single concurrent recording.** Only one recording
  can be active at a time. Starting a second errors out.
- **No cloud transcription.** Whisper runs locally only.
  There is no option to use a cloud speech-to-text API.

## Testing

Automated tests cover configuration parsing, audio
resampling, WER (Word Error Rate) calculation, and
recording retention logic:

```sh
cargo test
```

Transcription accuracy tests run against fixture WAV
files and require a downloaded Whisper model:

```sh
# Generate synthetic speech fixtures (requires espeak-ng)
./hearme-core/tests/fixtures/generate.sh

# Run accuracy tests
cargo test -p hearme-core --test transcription -- --ignored
```

For manual release verification, see the
[release checklist].

[rustup]: https://rustup.rs
[vs-build-tools]: https://visualstudio.microsoft.com/visual-cpp-build-tools/
[skhd]: https://github.com/koekeishiya/skhd
[release checklist]: ./release-checklist.md
