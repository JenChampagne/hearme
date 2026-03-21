use hearme_core::Result;

pub fn copy_to_clipboard(text: &str) -> Result<()> {
    // On Linux, prefer wl-copy (Wayland) or xclip (X11). These handle
    // clipboard persistence correctly by daemonizing themselves.
    #[cfg(target_os = "linux")]
    {
        if try_command("wl-copy", &[], text).is_ok() {
            return Ok(());
        }
        if try_command("xclip", &["-selection", "clipboard"], text).is_ok() {
            return Ok(());
        }
    }

    // Fallback: arboard (macOS, Windows, or Linux without wl-copy/xclip)
    let mut clipboard = arboard::Clipboard::new()?;
    clipboard.set_text(text)?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn try_command(cmd: &str, args: &[&str], text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(text.as_bytes())?;
    }

    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(format!("{cmd} exited {status}")))
    }
}
