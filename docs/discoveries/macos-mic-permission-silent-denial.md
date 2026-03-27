# macOS Microphone Permission: Silent Denial

Discovered 2026-03-26 while setting up hearme on an
M1 MacBook Pro running macOS 15.2.

## Symptom

hearme records a WAV file with the correct duration but
the audio is completely silent. No error is reported.
The macOS microphone amplitude indicator in System
Settings shows the mic is working. Whisper transcribes
only fragments or nothing at all.

## Root Cause

macOS TCC (Transparency, Consent, and Control) silently
denies microphone access when the requesting process
is not associated with a GUI app that has been granted
permission. CoreAudio does not return an error. It
delivers zero samples. The WAV file gets written with
the correct duration but contains silence.

## When This Happens

### SSH sessions

Processes spawned over SSH are children of `sshd`, which
is not a GUI application. macOS will never show a
permission prompt over SSH. The mic is silently denied
with no indication of failure.

### tmux started from SSH

tmux uses a client-server architecture. The server
process starts once and persists. If the tmux server
was started from an SSH session, all processes inside
that tmux session are children of the server, which is
a child of sshd. Attaching to that tmux session from a
GUI terminal does not re-parent the server. Mic access
is silently denied.

### Daemon/background processes without a GUI ancestor

hearme spawns a background daemon with `process_group(0)`
and stdin/stdout/stderr redirected to `/dev/null`. macOS
traces the process tree to find the "responsible" GUI
app. If there is no GUI app in the ancestry (e.g., the
daemon was spawned from an SSH-originated tmux session),
mic access is silently denied.

## When It Works

### GUI terminal app with mic permission

If Terminal.app, iTerm2, or another terminal emulator
has been granted mic permission, processes launched from
it (including hearme's daemon) inherit that permission.
macOS traces the process tree back to the terminal app.

### Raycast with mic permission

When hearme is launched via a Raycast Script Command,
Raycast is the responsible GUI app. Once Raycast has mic
permission, hearme's daemon inherits it.

### tmux started from a GUI app with mic permission

If the tmux server was started from a GUI terminal that
has mic permission, all processes inside tmux sessions
inherit that permission. The key is which context
started the tmux server, not which context attached to
it later.

## How to Fix

### First-time setup (must be done physically at the Mac)

1. Open a GUI terminal app (Terminal.app, iTerm2, etc.)
   directly -- not through tmux, not through SSH.

2. Run a command that triggers mic access through a
   high-level API that macOS recognizes:

   ```sh
   ffmpeg -f avfoundation -i ":default" -t 3 /tmp/mic-test.wav
   ```

   macOS will show the permission prompt. Grant it.

3. Verify the recording has audio:

   ```sh
   afplay /tmp/mic-test.wav
   ```

4. If using Raycast, trigger hearme from Raycast.
   Raycast will also prompt for mic permission on first
   use. Grant it.

### If tmux mic access is needed

Kill the existing tmux server and restart it from a GUI
terminal that already has mic permission:

```sh
tmux kill-server
# Then open a new tmux session from the GUI terminal
tmux new
```

The new server process inherits the terminal app's
permissions.

## Why cpal Doesn't Trigger the Permission Prompt

cpal uses CoreAudio's AudioUnit API at a low level.
On recent macOS versions, this API does not reliably
trigger the TCC permission dialog. Higher-level APIs
like AVFoundation (used by ffmpeg's avfoundation input)
do trigger it. This means hearme (and any cpal-based
app) may need another tool to "prime" the mic permission
for the hosting app before it will receive audio.

## Why There Is No Error

Apple designed TCC to fail silently for microphone
access. The rationale is privacy: if an app could detect
that mic access was denied, it could nag the user or
behave differently. Instead, CoreAudio delivers a valid
audio stream of zeros. The app has no way to distinguish
"the user is in a silent room" from "permission was
denied." This is by design, not a bug.

## Diagnostic Checklist

1. Is the WAV file the right duration but silent?
   -> TCC denial. Check mic permissions.

2. Is the hosting app in System Settings > Privacy &
   Security > Microphone?
   -> If not, it needs to be added (see fix above).

3. Are you running through SSH or a tmux server started
   from SSH?
   -> Mic access will never work. Use a GUI terminal.

4. Is there no "+" button in the Microphone privacy
   pane to manually add apps?
   -> Normal on recent macOS. Apps are added only when
   they trigger the prompt through a recognized API.
   Use ffmpeg to prime the permission.

5. Did cpal report any errors?
   -> It won't. CoreAudio delivers silence, not errors.
