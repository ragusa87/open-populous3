//! Opens a web page in the player's own browser, through the system's opener.

use std::process::{Command, Stdio};

/// The system's opener for `url` on `os` (`std::env::consts::OS`): a program and its arguments.
fn opener(os: &str, url: &str) -> (&'static str, Vec<String>) {
    match os {
        "windows" => (
            "rundll32",
            vec!["url.dll,FileProtocolHandler".into(), url.into()],
        ),
        "macos" => ("open", vec![url.into()]),
        _ => ("xdg-open", vec![url.into()]),
    }
}

/// Opens `url`; an error when the system has no opener.
pub fn open(url: &str) -> std::io::Result<()> {
    let (program, args) = opener(std::env::consts::OS, url);
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_has_its_opener_given_the_url_last() {
        for (os, program) in [
            ("linux", "xdg-open"),
            ("macos", "open"),
            ("windows", "rundll32"),
        ] {
            let (found, args) = opener(os, "https://example.org");
            assert_eq!(found, program);
            assert_eq!(args.last().unwrap(), "https://example.org");
        }
    }
}
