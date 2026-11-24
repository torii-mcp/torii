use crate::error::{Error, Result};
use crate::runtime::program;
use serde::Serialize;
use std::collections::HashMap;
use std::process::Stdio;
use tokio::process::Command;

const SIGNAL_EXIT: i32 = 143;

#[derive(Debug, Clone, Serialize)]
pub struct ExecutionResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub truncated: bool,
    /// How the output bytes were read: `utf-8`, or the Windows ANSI code page
    /// (`cp1252`, say) when the program did not write UTF-8.
    pub encoding: String,
    /// Some bytes fit no encoding Torii tried and are now U+FFFD. The original
    /// text is lost, so whoever reads it must not take it as exact.
    pub lossy: bool,
}

pub struct RunningCommand {
    program: String,
    child: tokio::process::Child,
    max_output_bytes: usize,
}

impl RunningCommand {
    pub async fn wait(self) -> Result<ExecutionResult> {
        let output = self
            .child
            .wait_with_output()
            .await
            .map_err(|source| Error::Spawn {
                program: self.program,
                source,
            })?;
        let stdout = bounded_text(&output.stdout, self.max_output_bytes);
        let remaining = self.max_output_bytes.saturating_sub(stdout.kept);
        let stderr = bounded_text(&output.stderr, remaining);
        // A stream that fell back names the fallback: that is the news.
        let encoding = if stdout.encoding == UTF8 {
            stderr.encoding
        } else {
            stdout.encoding
        };
        Ok(ExecutionResult {
            exit_code: output.status.code().unwrap_or(SIGNAL_EXIT),
            truncated: stdout.cut || stderr.cut,
            encoding,
            lossy: stdout.lossy || stderr.lossy,
            stdout: stdout.text,
            stderr: stderr.text,
        })
    }
}

pub async fn run_command(
    program: &str,
    args_prefix: &[String],
    args: &[String],
    persistent_env: &[(String, String)],
    auth_env: &[(String, String)],
    max_output_bytes: usize,
) -> Result<ExecutionResult> {
    run_command_with_removed_env(
        program,
        args_prefix,
        args,
        persistent_env,
        auth_env,
        &[],
        max_output_bytes,
    )
    .await
}

pub async fn run_command_with_removed_env(
    program: &str,
    args_prefix: &[String],
    args: &[String],
    persistent_env: &[(String, String)],
    auth_env: &[(String, String)],
    removed_env: &[&str],
    max_output_bytes: usize,
) -> Result<ExecutionResult> {
    spawn_command_with_removed_env(
        program,
        args_prefix,
        args,
        persistent_env,
        auth_env,
        removed_env,
        max_output_bytes,
    )?
    .wait()
    .await
}

pub fn spawn_command_with_removed_env(
    program: &str,
    args_prefix: &[String],
    args: &[String],
    persistent_env: &[(String, String)],
    auth_env: &[(String, String)],
    removed_env: &[&str],
    max_output_bytes: usize,
) -> Result<RunningCommand> {
    let mut command = Command::new(program::resolve(program)?);
    command
        .args(args_prefix)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    force_utf8_output(&mut command);
    remove_environment(&mut command, removed_env);
    command.envs(persistent_env.iter().cloned());
    command.envs(auth_env.iter().cloned());
    let child = command.spawn().map_err(|source| Error::Spawn {
        program: program.to_string(),
        source,
    })?;
    Ok(RunningCommand {
        program: program.into(),
        child,
        max_output_bytes,
    })
}

/// What a validation command said about a candidate session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Validation {
    Accepted,
    /// The command refused. `reason` is the last line it wrote to stderr, for
    /// the human in the authentication window only; it never goes to a log.
    Rejected {
        exit_code: i32,
        reason: Option<String>,
    },
}

impl Validation {
    pub fn accepted(&self) -> bool {
        matches!(self, Self::Accepted)
    }
}

/// Longest stderr line kept, in characters: enough for any CLI error.
const VALIDATION_REASON_MAX_CHARS: usize = 400;

pub async fn validate_command_with_removed_env(
    program: &str,
    args: &[String],
    persistent_env: &[(String, String)],
    auth_env: &[(String, String)],
    removed_env: &[&str],
) -> Result<Validation> {
    let mut command = Command::new(program::resolve(program)?);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    force_utf8_output(&mut command);
    remove_environment(&mut command, removed_env);
    command.envs(persistent_env.iter().cloned());
    command.envs(auth_env.iter().cloned());
    let output = command.output().await.map_err(|source| Error::Spawn {
        program: program.to_string(),
        source,
    })?;
    if output.status.success() {
        return Ok(Validation::Accepted);
    }
    Ok(Validation::Rejected {
        exit_code: output.status.code().unwrap_or(SIGNAL_EXIT),
        reason: last_line(&String::from_utf8_lossy(&output.stderr)),
    })
}

/// The last non-empty line of a program's stderr: where CLIs put the error that
/// made them fail. Bounded so a misbehaving program cannot flood a message.
pub fn last_line(stderr: &str) -> Option<String> {
    stderr
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .map(|line| line.chars().take(VALIDATION_REASON_MAX_CHARS).collect())
}

pub fn interpolate_environment(
    templates: &std::collections::BTreeMap<String, String>,
    fields: &HashMap<String, String>,
) -> Vec<(String, String)> {
    templates
        .iter()
        .filter_map(|(target, template)| {
            let source = template
                .strip_prefix("${")
                .and_then(|s| s.strip_suffix('}'))?;
            fields
                .get(source)
                .map(|value| (target.clone(), value.clone()))
        })
        .collect()
}

/// Python CLIs write to a pipe in the locale encoding, which on Windows is the
/// ANSI code page (cp1252): each accented letter would reach Torii as a single
/// byte that is not UTF-8. These variables ask Python for UTF-8, which also keeps
/// characters the code page cannot hold. They are a request, not a guarantee: a
/// launcher that starts Python isolated (`-I`, as pyapp does for the Snowflake
/// CLI) ignores them, and `bounded_text` covers that case. Programs that are not
/// Python ignore them too, and a provider `.env`, applied afterwards, can still
/// override them.
const UTF8_OUTPUT_ENV: [(&str, &str); 2] = [("PYTHONUTF8", "1"), ("PYTHONIOENCODING", "utf-8")];

fn force_utf8_output(command: &mut Command) {
    command.envs(UTF8_OUTPUT_ENV);
}

const UTF8: &str = "utf-8";

struct BoundedText {
    text: String,
    /// Bytes of the original output behind `text`, to share the output limit.
    kept: usize,
    cut: bool,
    encoding: String,
    lossy: bool,
}

/// Reads at most `limit` bytes of a provider's output. Every provider goes
/// through here, so no provider needs encoding settings of its own:
///
/// 1. output that is valid UTF-8 is read as UTF-8;
/// 2. otherwise, on Windows, it is read in the ANSI code page, which is what a
///    program writes to a pipe when it does not choose (Python included);
/// 3. only bytes that fit neither become U+FFFD, and `lossy` says so.
///
/// A cut never splits a UTF-8 character.
fn bounded_text(bytes: &[u8], limit: usize) -> BoundedText {
    let utf8 = std::str::from_utf8(bytes).is_ok();
    let cut = bytes.len() > limit;
    let mut end = bytes.len().min(limit);
    if cut && utf8 {
        // Step back to the start of the character the limit falls in.
        while end > 0 && is_continuation(bytes[end]) {
            end -= 1;
        }
    }
    let kept = &bytes[..end];
    let (text, encoding, lossy) = if utf8 {
        (decode_utf8(kept), UTF8.to_string(), false)
    } else {
        match ansi::decode(kept) {
            Some((text, encoding)) => (text, encoding, false),
            None => (decode_utf8(kept), UTF8.to_string(), true),
        }
    };
    BoundedText {
        text,
        kept: end,
        cut,
        encoding,
        lossy,
    }
}

fn decode_utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn is_continuation(byte: u8) -> bool {
    byte & 0b1100_0000 == 0b1000_0000
}

#[cfg(windows)]
mod ansi {
    use windows_sys::Win32::Globalization::{GetACP, MultiByteToWideChar, MB_ERR_INVALID_CHARS};

    const CP_UTF8: u32 = 65001;

    /// Decodes `bytes` in the system ANSI code page, naming it (`cp1252`).
    /// `None` when that code page is UTF-8 itself, or the bytes are not valid in
    /// it either.
    pub fn decode(bytes: &[u8]) -> Option<(String, String)> {
        // SAFETY: GetACP takes no arguments and only reads system settings.
        let code_page = unsafe { GetACP() };
        if code_page == CP_UTF8 {
            return None;
        }
        let name = format!("cp{code_page}");
        if bytes.is_empty() {
            return Some((String::new(), name));
        }
        let length = i32::try_from(bytes.len()).ok()?;
        // SAFETY: the input pointer and length describe `bytes`; a null output
        // with size 0 asks only for the size needed.
        let needed = unsafe {
            MultiByteToWideChar(
                code_page,
                MB_ERR_INVALID_CHARS,
                bytes.as_ptr(),
                length,
                std::ptr::null_mut(),
                0,
            )
        };
        let capacity = usize::try_from(needed).ok().filter(|size| *size > 0)?;
        let mut wide = vec![0u16; capacity];
        // SAFETY: `wide` holds exactly `needed` UTF-16 units, as asked above.
        let written = unsafe {
            MultiByteToWideChar(
                code_page,
                MB_ERR_INVALID_CHARS,
                bytes.as_ptr(),
                length,
                wide.as_mut_ptr(),
                needed,
            )
        };
        wide.truncate(usize::try_from(written).ok().filter(|size| *size > 0)?);
        Some((String::from_utf16_lossy(&wide), name))
    }

    /// The system ANSI code page, for tests that depend on it.
    #[cfg(test)]
    pub fn code_page() -> u32 {
        // SAFETY: as above.
        unsafe { GetACP() }
    }
}

#[cfg(not(windows))]
mod ansi {
    /// Outside Windows the locale is UTF-8 in practice: there is no second
    /// encoding to try.
    pub fn decode(_bytes: &[u8]) -> Option<(String, String)> {
        None
    }
}

fn remove_environment(command: &mut Command, removed_env: &[&str]) {
    for name in removed_env {
        command.env_remove(name);
    }
    if removed_env.contains(&"AWS_ENDPOINT_URL") {
        for (name, _) in std::env::vars_os() {
            let text = name.to_string_lossy();
            if text.to_ascii_uppercase().starts_with("AWS_ENDPOINT_URL_") {
                command.env_remove(name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows has no way to launch a batch wrapper without `cmd.exe`, and the
    /// Azure CLI ships exactly that. What must hold is that the argument vector
    /// survives as data: `cmd.exe` may load the wrapper, but it must never treat
    /// an argument as a command of its own.
    #[cfg(windows)]
    #[tokio::test]
    async fn a_batch_wrapper_receives_arguments_as_data_not_as_commands() {
        let temp = tempfile::TempDir::new().unwrap();
        let breach = temp.path().join("breach.txt");
        let wrapper = temp.path().join("tool.cmd");
        std::fs::write(&wrapper, "@echo off\r\necho ARGS %*\r\n").unwrap();
        let program = wrapper.to_string_lossy().to_string();
        let args = vec![
            "get".to_string(),
            format!("& echo breach> {}", breach.display()),
            "a|b".to_string(),
            "c^d".to_string(),
        ];

        let result = run_command(&program, &[], &args, &[], &[], 64 * 1024)
            .await
            .unwrap();

        assert_eq!(result.exit_code, 0);
        assert!(
            result.stdout.contains("& echo breach") && result.stdout.contains("a|b"),
            "arguments must reach the wrapper intact: {:?}",
            result.stdout
        );
        assert!(
            !breach.exists(),
            "cmd.exe reinterpreted an argument as a command"
        );
    }

    /// An argument the batch quoting cannot express must fail the launch, never
    /// reach `cmd.exe` in an ambiguous form.
    #[cfg(windows)]
    #[tokio::test]
    async fn a_batch_wrapper_rejects_an_argument_it_cannot_quote() {
        let temp = tempfile::TempDir::new().unwrap();
        let wrapper = temp.path().join("tool.cmd");
        std::fs::write(&wrapper, "@echo off\r\necho ARGS %*\r\n").unwrap();
        let program = wrapper.to_string_lossy().to_string();

        let error = run_command(
            &program,
            &[],
            &["get".to_string(), "line\nbreak".to_string()],
            &[],
            &[],
            64 * 1024,
        )
        .await
        .unwrap_err();

        assert!(matches!(error, Error::Spawn { .. }), "unexpected: {error}");
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_command_missing_from_path_fails_before_any_launch() {
        let error = run_command(
            "executable-that-must-not-run",
            &[],
            &["get".to_string()],
            &[],
            &[],
            64 * 1024,
        )
        .await
        .unwrap_err();

        assert!(
            matches!(error, Error::ProgramNotFound { .. }),
            "unexpected: {error}"
        );
    }

    /// A rejected session must tell the human why: the validator's last stderr
    /// line, not a generic refusal.
    #[cfg(windows)]
    #[tokio::test]
    async fn a_rejected_validation_reports_the_last_stderr_line() {
        let temp = tempfile::TempDir::new().unwrap();
        let refuses = temp.path().join("refuses.cmd");
        std::fs::write(
            &refuses,
            "@echo off\r\necho. 1>&2\r\necho An error occurred (ExpiredToken) 1>&2\r\necho. 1>&2\r\nexit /b 254\r\n",
        )
        .unwrap();
        let accepts = temp.path().join("accepts.cmd");
        std::fs::write(&accepts, "@echo off\r\nexit /b 0\r\n").unwrap();
        let silent = temp.path().join("silent.cmd");
        std::fs::write(&silent, "@echo off\r\nexit /b 3\r\n").unwrap();

        let run = |path: &std::path::Path| {
            let program = path.to_string_lossy().to_string();
            async move {
                validate_command_with_removed_env(&program, &[], &[], &[], &[])
                    .await
                    .unwrap()
            }
        };

        assert_eq!(
            run(&refuses).await,
            Validation::Rejected {
                exit_code: 254,
                reason: Some("An error occurred (ExpiredToken)".into()),
            }
        );
        assert_eq!(run(&accepts).await, Validation::Accepted);
        assert_eq!(
            run(&silent).await,
            Validation::Rejected {
                exit_code: 3,
                reason: None,
            }
        );
    }

    /// The refusal reason survives a validator that floods stdout: stdout is
    /// discarded, so it cannot use up the room meant for stderr.
    #[cfg(windows)]
    #[tokio::test]
    async fn a_noisy_stdout_does_not_hide_the_refusal_reason() {
        let temp = tempfile::TempDir::new().unwrap();
        let noisy = temp.path().join("noisy.cmd");
        std::fs::write(
            &noisy,
            "@echo off\r\nfor /l %%i in (1,1,2000) do echo filler line %%i\r\necho token expired 1>&2\r\nexit /b 1\r\n",
        )
        .unwrap();
        let program = noisy.to_string_lossy().to_string();

        let validation = validate_command_with_removed_env(&program, &[], &[], &[], &[])
            .await
            .unwrap();

        assert_eq!(
            validation,
            Validation::Rejected {
                exit_code: 1,
                reason: Some("token expired".into()),
            }
        );
    }

    #[test]
    fn output_truncation_keeps_utf8_valid() {
        let bounded = bounded_text("ábc".as_bytes(), 3);
        assert_eq!(bounded.text, "áb");
        assert_eq!(bounded.encoding, "utf-8");
        assert!(bounded.cut && !bounded.lossy);

        let bounded = bounded_text("aá".as_bytes(), 2);
        assert_eq!(bounded.text, "a");
        assert_eq!(bounded.kept, 1);
        assert!(bounded.cut && !bounded.lossy);
    }

    /// What a Python CLI launched isolated writes to a pipe on Windows: cp1252,
    /// where `ç` is 0xE7 and `ã` is 0xE3. It must reach the agent as written.
    #[cfg(windows)]
    #[test]
    fn ansi_output_is_read_in_the_ansi_code_page() {
        if ansi::code_page() != 1252 {
            return; // The bytes below are cp1252; another code page reads them otherwise.
        }
        let bounded = bounded_text(b"Extra\xe7\xe3o Paralela", 64);
        assert_eq!(bounded.text, "Extração Paralela");
        assert_eq!(bounded.encoding, "cp1252");
        assert!(!bounded.lossy && !bounded.cut);

        // A cut in ANSI output is a plain byte count: no character spans bytes.
        let bounded = bounded_text(b"m\xe1quina", 2);
        assert_eq!(bounded.text, "má");
        assert!(bounded.cut && !bounded.lossy);
    }

    /// Where no second encoding exists, bytes that are not UTF-8 are replaced
    /// and the result says so, instead of passing an altered text as exact.
    #[cfg(not(windows))]
    #[test]
    fn output_that_fits_no_encoding_is_reported_as_lossy() {
        let bounded = bounded_text(b"Extra\xe7\xe3o", 64);
        assert_eq!(bounded.text, "Extra\u{FFFD}\u{FFFD}o");
        assert_eq!(bounded.encoding, "utf-8");
        assert!(bounded.lossy);
    }

    /// stdout and stderr are read each on its own, and the result names the
    /// fallback whichever stream needed it.
    #[cfg(windows)]
    #[tokio::test]
    async fn each_stream_is_decoded_on_its_own() {
        if ansi::code_page() != 1252 {
            return;
        }
        let temp = tempfile::TempDir::new().unwrap();
        let ansi_file = temp.path().join("ansi.txt");
        std::fs::write(&ansi_file, b"m\xe1quina\r\n").unwrap();
        let utf8_file = temp.path().join("utf8.txt");
        std::fs::write(&utf8_file, "inicialização\r\n").unwrap();
        let wrapper = temp.path().join("mixed.cmd");
        std::fs::write(
            &wrapper,
            format!(
                "@echo off\r\ntype \"{}\"\r\ntype \"{}\" 1>&2\r\n",
                ansi_file.display(),
                utf8_file.display()
            ),
        )
        .unwrap();
        let program = wrapper.to_string_lossy().to_string();

        let result = run_command(&program, &[], &[], &[], &[], 64 * 1024)
            .await
            .unwrap();

        assert_eq!(result.stdout.trim(), "máquina");
        assert_eq!(result.stderr.trim(), "inicialização");
        assert_eq!(result.encoding, "cp1252");
        assert!(!result.lossy);
    }

    /// The child is asked for UTF-8, and the provider `.env` keeps the last word.
    #[cfg(windows)]
    #[tokio::test]
    async fn the_child_is_asked_for_utf8_output() {
        let temp = tempfile::TempDir::new().unwrap();
        let wrapper = temp.path().join("env.cmd");
        std::fs::write(
            &wrapper,
            "@echo off\r\necho UTF8=%PYTHONUTF8% IO=%PYTHONIOENCODING%\r\n",
        )
        .unwrap();
        let program = wrapper.to_string_lossy().to_string();

        let result = run_command(&program, &[], &[], &[], &[], 64 * 1024)
            .await
            .unwrap();
        assert!(
            result.stdout.contains("UTF8=1 IO=utf-8"),
            "{:?}",
            result.stdout
        );

        let overridden = [("PYTHONIOENCODING".to_string(), "utf-16".to_string())];
        let result = run_command(&program, &[], &[], &overridden, &[], 64 * 1024)
            .await
            .unwrap();
        assert!(result.stdout.contains("IO=utf-16"), "{:?}", result.stdout);
    }

    #[test]
    fn environment_templates_only_use_declared_values() {
        let templates = [
            ("TOKEN".into(), "${SESSION}".into()),
            ("LITERAL".into(), "x".into()),
        ]
        .into_iter()
        .collect();
        let fields = [("SESSION".into(), "secret".into())].into_iter().collect();
        assert_eq!(
            interpolate_environment(&templates, &fields),
            vec![("TOKEN".into(), "secret".into())]
        );
    }
}
