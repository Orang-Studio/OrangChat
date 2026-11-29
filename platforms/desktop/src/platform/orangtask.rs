use std::io::Write;
use std::process::{Command, Stdio};
pub const ORANGTASK_DBUS_DEST: &str = "lt.oranges.orangtask";
pub const ORANGTASK_WEB_URL: &str = "https://task.oranges.lt";
pub fn format_task_text(title: &str, context: &str) -> String {
    let clean_title: String = title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let clean_ctx: String = context
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let combined = if clean_ctx.is_empty() {
        clean_title
    } else {
        format!("{clean_title} ({clean_ctx})")
    };
    combined.chars().take(240).collect()
}

pub fn quick_add_web_url(task_text: &str) -> String {
    let encoded: String = url::form_urlencoded::byte_serialize(task_text.as_bytes()).collect();
    format!("{ORANGTASK_WEB_URL}/?quickAdd={encoded}")
}

fn copy_to_clipboard(text: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let candidates: &[(&str, &[&str])] = if wayland {
            &[
                ("wl-copy", &[]),
                ("xclip", &["-selection", "clipboard"]),
                ("xsel", &["--clipboard", "--input"]),
            ]
        } else {
            &[
                ("xclip", &["-selection", "clipboard"]),
                ("xsel", &["--clipboard", "--input"]),
                ("wl-copy", &[]),
            ]
        };
        for (bin, args) in candidates {
            if let Ok(mut child) = Command::new(bin)
                .args(*args)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                if let Ok(status) = child.wait() {
                    if status.success() {
                        return true;
                    }
                }
            }
        }
        false
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(mut child) = Command::new("clip")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            return child.wait().is_ok_and(|s| s.success());
        }
        false
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(mut child) = Command::new("pbcopy")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            return child.wait().is_ok_and(|s| s.success());
        }
        false
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    {
        let _ = text;
        false
    }
}

#[cfg(target_os = "linux")]
fn invoke_local_quick_add() -> bool {
    Command::new("dbus-send")
        .args([
            "--session",
            "--print-reply",
            "--reply-timeout=1500",
            "--dest=lt.oranges.orangtask",
            "--type=method_call",
            "/app",
            "lt.oranges.orangtask.App.QuickAdd",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn add_task(title: &str, context: &str) -> Result<String, String> {
    let formatted = format_task_text(title, context);
    if formatted.is_empty() {
        return Err("Task title cannot be empty".into());
    }
    let _ = copy_to_clipboard(&formatted);
    #[cfg(target_os = "linux")]
    {
        if invoke_local_quick_add() {
            return Ok("Opened OrangTask Quick Add (task copied)".into());
        }
    }
    let url = quick_add_web_url(&formatted);
    crate::platform::open_external_url(&url)?;
    Ok("Opened OrangTask in browser (task copied)".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_task_and_builds_quick_add_url() {
        assert_eq!(format_task_text("  Ship   v2  ", ""), "Ship v2");
        assert_eq!(
            format_task_text("Fix bug", "#general"),
            "Fix bug (#general)"
        );
        assert_eq!(
            quick_add_web_url("Fix bug & deploy"),
            "https://task.oranges.lt/?quickAdd=Fix+bug+%26+deploy"
        );
    }
}