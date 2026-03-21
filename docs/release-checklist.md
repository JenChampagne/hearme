# Release Checklist

Manual verification steps for hearme releases. Work through
each section before tagging a release. Check items off as you
go. If something fails, fix it and re-run the relevant
section from the top.

## Build and Automated Tests

- [ ] Clean build: `cargo build --release`
- [ ] Clippy clean: `cargo clippy -- -D warnings`
- [ ] Formatted: `cargo fmt -- --check`
- [ ] Unit tests pass: `cargo test`
- [ ] Transcription accuracy tests pass:
      `cargo test -p hearme-core --test transcription -- --ignored`

## Fresh Install

Test with no existing config or state. Move your config
directory aside temporarily:
`mv ~/.config/hearme ~/.config/hearme.bak`

- [ ] `hearme setup` shows correct defaults and instructions
- [ ] `hearme model list` shows no models downloaded
- [ ] `hearme model download base.en` downloads successfully
- [ ] `hearme model list` shows base.en as downloaded
- [ ] Config file is created at the correct XDG path
- [ ] Restore config: `mv ~/.config/hearme.bak ~/.config/hearme`

## Core Recording Flow

- [ ] `hearme` starts recording (toggle mode, not active)
- [ ] Recording notification appears
- [ ] `hearme status` shows recording in progress with file path
- [ ] WAV file appears in recordings directory
- [ ] `hearme` stops and processes (toggle mode, active)
- [ ] Transcription output prints to stdout
- [ ] Stop notification appears with text preview
- [ ] Text is copied to clipboard (paste to verify)
- [ ] State file is cleaned up (`hearme status` shows idle)

## Explicit Subcommands

- [ ] `hearme record` starts recording
- [ ] `hearme stop` stops and processes
- [ ] `hearme status` shows correct state in both modes

## CLI Options

- [ ] `--model tiny.en` uses specified model
      (download tiny.en first if needed)
- [ ] `--raw` skips LLM correction, outputs raw transcription
- [ ] `--context technical` uses the technical correction prompt
- [ ] `--no-clipboard` does not modify clipboard
      (clear clipboard first, verify it stays empty)
- [ ] `--quiet` suppresses stdout output and notifications
- [ ] `--verbose` shows whisper engine debug logs

## LLM Correction

Test each backend separately if you have multiple installed.

- [ ] Ollama running: correction is applied, output differs
      from `--raw`
- [ ] LM Studio running: correction is applied
- [ ] No LLM backend running: graceful fallback to raw text,
      no error
- [ ] Custom `api_url` in config.toml: correction hits the
      configured endpoint

## Error Handling

- [ ] `hearme record` while already recording: clear error
- [ ] `hearme stop` while not recording: clear error
- [ ] Transcription with no model downloaded: error with
      download instructions
- [ ] Recording with no audio input device: clear error
- [ ] Kill the daemon process mid-recording (`kill <pid>`),
      then run `hearme`: stale state is detected and cleaned up

## Recordings Management

- [ ] After several recordings, files accumulate in the
      recordings directory
- [ ] Duration retention: set `keep = "1m"` in config, wait,
      run hearme again. Old files are removed.
- [ ] Count retention: set `keep = 2` in config, do 4
      recordings. Only 2 newest remain.
- [ ] Recordings directory is created automatically if missing

## Clipboard

- [ ] Wayland (wl-copy): text is copied and pasteable
- [ ] X11 (xclip): text is copied (test under Xwayland or
      a native X session if available)
- [ ] `--no-clipboard`: clipboard contents unchanged after
      transcription

## Notifications

- [ ] Recording start: notification appears
- [ ] Transcription complete: notification appears with first
      80 chars of text
- [ ] `--quiet`: no notifications at all
- [ ] Notifications disabled in config: no notifications

## Transcription Quality

Do these with your own voice in a realistic environment.

- [ ] Clear speech, quiet room: output is accurate
- [ ] Moderate background noise: output is reasonable
- [ ] Fast speech: output captures most words
- [ ] Technical terms (e.g. "kubectl", "PostgreSQL",
      "async await"): terms are preserved, especially
      with `--context technical`
- [ ] Long recording (60+ seconds): completes without error,
      output covers full recording

## Cross-Platform (if applicable)

- [ ] macOS: `cargo build --release` succeeds
- [ ] macOS: basic record/stop/transcribe cycle works
- [ ] macOS: clipboard works (arboard fallback)
- [ ] GPU modes: test `--gpu cpu` and default `auto`

## Final Checks

- [ ] Version number in Cargo.toml is updated
- [ ] No uncommitted changes: `git status` is clean
- [ ] All of the above passed on the tagged commit
