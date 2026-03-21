pub fn recording_started() {
    if let Err(e) = notify_rust::Notification::new()
        .summary("hearme")
        .body("Recording...")
        .timeout(0) // persistent until replaced
        .show()
    {
        log::debug!("notification failed: {e}");
    }
}

pub fn transcription_complete(text: &str) {
    let preview: String = text.chars().take(80).collect();
    let body = if text.len() > 80 {
        format!("{preview}...")
    } else {
        preview
    };

    if let Err(e) = notify_rust::Notification::new()
        .summary("hearme")
        .body(&format!("Copied: {body}"))
        .timeout(5000)
        .show()
    {
        log::debug!("notification failed: {e}");
    }
}
