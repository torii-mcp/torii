//! What Tab offers after a given command line.
//!
//! The commands come from `help::COMMANDS`, the same list the help tests hold
//! every command to, so a new command completes as soon as it has its help.
//! Flags and the values of positional arguments are described here, per
//! command; the values themselves (providers, targets, themes, colors, agents)
//! are read from the configuration and from the code that defines them.

use crate::config::appearance::{Theme, NAMED_COLORS};
use crate::config::ConfigPaths;
use crate::help::COMMANDS;
use crate::providers::ProviderRegistry;

/// The agents `torii agent` knows, as `torii agent list` shows them.
pub(crate) const AGENTS: [&str; 10] = [
    "codex",
    "claude",
    "gemini",
    "cursor",
    "antigravity",
    "opencode",
    "copilot",
    "copilot-cli",
    "kiro",
    "pi",
];

/// What the configuration offers as values: every provider tool and its
/// target aliases. A configuration that does not load offers nothing.
#[derive(Debug, Default)]
pub(crate) struct Context {
    providers: Vec<ProviderValues>,
}

#[derive(Debug)]
struct ProviderValues {
    tool: String,
    target_aware: bool,
    targets: Vec<String>,
}

impl Context {
    pub(crate) fn load() -> Self {
        let Ok(registry) = ConfigPaths::discover().and_then(|paths| ProviderRegistry::load(&paths))
        else {
            return Self::default();
        };
        let mut providers = registry
            .providers()
            .map(|provider| {
                let mut targets = provider
                    .target_names()
                    .map(str::to_owned)
                    .collect::<Vec<_>>();
                targets.sort();
                ProviderValues {
                    tool: provider.config.tool.clone(),
                    target_aware: provider.uses_targets(),
                    targets,
                }
            })
            .collect::<Vec<_>>();
        providers.sort_by(|a, b| a.tool.cmp(&b.tool));
        Self { providers }
    }

    fn tools(&self) -> impl Iterator<Item = String> + '_ {
        self.providers.iter().map(|provider| provider.tool.clone())
    }

    fn target_tools(&self) -> impl Iterator<Item = String> + '_ {
        self.providers
            .iter()
            .filter(|provider| provider.target_aware)
            .map(|provider| provider.tool.clone())
    }

    fn targets_of(&self, tool: &str) -> Vec<String> {
        self.providers
            .iter()
            .find(|provider| provider.tool == tool)
            .map(|provider| provider.targets.clone())
            .unwrap_or_default()
    }

    fn all_targets(&self) -> Vec<String> {
        let mut targets = self
            .providers
            .iter()
            .flat_map(|provider| provider.targets.iter().cloned())
            .collect::<Vec<_>>();
        targets.sort();
        targets.dedup();
        targets
    }
}

/// A kind of value an argument takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Value {
    Tools,
    TargetTools,
    /// The aliases of the provider named by the positional argument at index.
    TargetsOf(usize),
    AllTargets,
    Agents,
    Themes,
    Colors,
    LogOutput,
    Formats,
    /// Something free, such as a number, a path or a name to create.
    Free,
}

const LOG_FILTERS: &[&str] = &[
    "--provider",
    "--target",
    "--allowed",
    "--denied",
    "--errors",
    "--running",
    "--agent",
    "--human",
    "--since",
    "--until",
    "--text",
];

/// The flags a command takes.
fn flags(command: &[&str]) -> Vec<&'static str> {
    match command {
        ["desktop" | "autocomplete", "install"] => vec!["--detected"],
        ["self", "upgrade"] => vec!["--check"],
        ["target", "add"] => vec![
            "--context",
            "--provider",
            "--scope",
            "--expect",
            "--profile",
            "--account-id",
            "--region",
        ],
        ["target", "activate"] => vec!["--for", "--add"],
        ["target", "remove"] => vec!["--force"],
        ["policy", "edit"] => vec!["--create"],
        ["agent", "install"] => vec!["--hook", "--yes"],
        ["agent", "uninstall"] => vec!["--hook"],
        ["log", "tail"] => vec!["-n", "--follow"],
        ["log", "search"] => [LOG_FILTERS, &["-n"]].concat(),
        ["log", "show"] => vec!["--output"],
        ["log", "export"] => [LOG_FILTERS, &["--format", "--file", "--with-output"]].concat(),
        _ => Vec::new(),
    }
}

/// The value a flag takes, or `None` for a switch.
fn flag_value(flag: &str) -> Option<Value> {
    match flag {
        "--provider" => Some(Value::Tools),
        "--target" => Some(Value::AllTargets),
        "--format" => Some(Value::Formats),
        "--context" | "--scope" | "--expect" | "--profile" | "--account-id" | "--region"
        | "--for" | "-n" | "--since" | "--until" | "--text" | "--file" => Some(Value::Free),
        _ => None,
    }
}

/// The value of the positional argument at `index` of a command.
fn positional(command: &[&str], index: usize) -> Option<Value> {
    use Value::*;
    let value = match (command, index) {
        (["reauth"], 0) => Tools,
        (["reauth"], 1) => TargetsOf(0),
        (["provider", "setup" | "apply" | "upgrade"], 0) => Tools,
        (["policy", "show" | "edit"], 0) => Tools,
        (["policy", "show" | "edit"], 1) => TargetsOf(0),
        (["target", "add" | "clear" | "status" | "check" | "list"], 0) => TargetTools,
        (["target", "activate" | "show" | "rename" | "remove"], 0) => TargetTools,
        (["target", "activate" | "show" | "rename" | "remove"], 1) => TargetsOf(0),
        (["agent", "install" | "status" | "check" | "uninstall"], 0) => Agents,
        (["config", "theme", "set" | "test"], 0) => Themes,
        (["config", "folded-bar-color" | "fbc", "set" | "test"], 0) => Colors,
        (["config", "log-output", "set"], 0) => LogOutput,
        _ => return None,
    };
    Some(value)
}

fn values(context: &Context, value: Value, arguments: &[&str]) -> Vec<String> {
    match value {
        Value::Tools => context.tools().collect(),
        Value::TargetTools => context.target_tools().collect(),
        Value::TargetsOf(index) => arguments
            .get(index)
            .map(|tool| context.targets_of(tool))
            .unwrap_or_default(),
        Value::AllTargets => context.all_targets(),
        Value::Agents => AGENTS.iter().map(|agent| agent.to_string()).collect(),
        Value::Themes => Theme::ALL
            .iter()
            .map(|theme| theme.name().to_owned())
            .collect(),
        Value::Colors => NAMED_COLORS
            .iter()
            .map(|color| color.name.to_owned())
            .chain(["theme".to_owned()])
            .collect(),
        Value::LogOutput => vec!["full".into(), "none".into()],
        Value::Formats => vec!["json".into(), "md".into()],
        Value::Free => Vec::new(),
    }
}

/// The candidates for the word being typed, `current`, after the words
/// `before` (without `torii` itself).
pub(crate) fn candidates(context: &Context, before: &[&str], current: &str) -> Vec<String> {
    // The longest run of leading words that is a command.
    let depth = (0..=before.len())
        .rev()
        .find(|&count| COMMANDS.contains(&&before[..count]))
        .unwrap_or(0);
    let command = &before[..depth];
    let rest = &before[depth..];

    let mut offered = Vec::new();
    if let Some(value) = rest.last().and_then(|flag| flag_value(flag)) {
        // The word is the value of the flag just before it.
        offered = values(context, value, &[]);
    } else {
        let arguments = positional_arguments(rest);
        if rest.is_empty() {
            offered.extend(subcommands(command));
        }
        if let Some(value) = positional(command, arguments.len()) {
            offered.extend(values(context, value, &arguments));
        }
        offered.extend(
            flags(command)
                .into_iter()
                .filter(|flag| !rest.contains(flag))
                .map(str::to_owned),
        );
    }

    let mut seen = std::collections::HashSet::new();
    let matching = offered
        .into_iter()
        .filter(|candidate| candidate.starts_with(current))
        .filter(|candidate| seen.insert(candidate.clone()))
        .collect::<Vec<_>>();
    // Flags stay out of the way of commands and values until a dash asks for
    // them, unless they are all there is to offer.
    let has_words = matching.iter().any(|candidate| !candidate.starts_with('-'));
    if current.starts_with('-') || !has_words {
        matching
    } else {
        matching
            .into_iter()
            .filter(|candidate| !candidate.starts_with('-'))
            .collect()
    }
}

/// The words after a command that are positional arguments: not flags, and
/// not the values of the flags before them.
fn positional_arguments<'a>(rest: &[&'a str]) -> Vec<&'a str> {
    let mut arguments = Vec::new();
    let mut skip_value = false;
    for word in rest {
        if skip_value {
            skip_value = false;
        } else if word.starts_with('-') {
            skip_value = flag_value(word).is_some();
        } else {
            arguments.push(*word);
        }
    }
    arguments
}

/// The words that extend `command` into a longer command.
fn subcommands(command: &[&str]) -> Vec<String> {
    COMMANDS
        .iter()
        .filter(|path| path.len() == command.len() + 1 && path.starts_with(command))
        .map(|path| path[command.len()].to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context {
        Context {
            providers: vec![
                ProviderValues {
                    tool: "aws".into(),
                    target_aware: false,
                    targets: vec![],
                },
                ProviderValues {
                    tool: "kubectl".into(),
                    target_aware: true,
                    targets: vec!["dev".into(), "prd".into()],
                },
            ],
        }
    }

    fn offer(line: &[&str], current: &str) -> Vec<String> {
        candidates(&context(), line, current)
    }

    #[test]
    fn completes_commands_from_the_help_list() {
        assert_eq!(offer(&[], "des"), ["desktop"]);
        assert_eq!(offer(&["desktop"], ""), ["install", "status", "check"]);
        assert!(offer(&[], "").contains(&"autocomplete".to_owned()));
        assert!(!offer(&[], "").iter().any(|word| word.is_empty()));
    }

    #[test]
    fn completes_values_from_the_configuration() {
        assert_eq!(offer(&["reauth"], ""), ["aws", "kubectl"]);
        assert_eq!(offer(&["reauth", "kubectl"], ""), ["dev", "prd"]);
        assert_eq!(offer(&["target", "activate"], ""), ["kubectl"]);
        assert_eq!(offer(&["target", "activate", "kubectl"], "p"), ["prd"]);
        assert_eq!(offer(&["policy", "show", "kubectl"], ""), ["dev", "prd"]);
    }

    #[test]
    fn completes_values_defined_in_code() {
        assert_eq!(
            offer(&["config", "theme", "set"], ""),
            ["dark", "light", "nord"]
        );
        assert!(offer(&["config", "fbc", "set"], "sal").contains(&"salvia".to_owned()));
        assert_eq!(
            offer(&["config", "log-output", "set"], ""),
            ["full", "none"]
        );
        assert_eq!(offer(&["agent", "install"], "cl"), ["claude"]);
    }

    #[test]
    fn flags_complete_after_a_dash_and_take_their_values() {
        assert_eq!(offer(&["desktop", "install"], "-"), ["--detected"]);
        assert_eq!(
            offer(&["target", "activate", "kubectl", "dev"], "--"),
            ["--for", "--add"]
        );
        assert_eq!(
            offer(&["log", "search", "--provider"], ""),
            ["aws", "kubectl"]
        );
        assert_eq!(offer(&["log", "export", "--format"], ""), ["json", "md"]);
        assert!(offer(&["target", "activate", "kubectl", "dev", "--for"], "").is_empty());
        assert_eq!(offer(&["log", "tail", "--follow"], "-"), ["-n"]);
    }

    #[test]
    fn flags_stay_out_of_the_way_until_a_dash() {
        assert_eq!(
            offer(&["target", "activate", "kubectl"], ""),
            ["dev", "prd"]
        );
    }

    #[test]
    fn a_flag_value_does_not_count_as_a_positional_argument() {
        assert_eq!(
            offer(&["target", "activate", "kubectl", "--for", "30"], ""),
            ["dev", "prd"]
        );
    }

    #[test]
    fn nothing_after_a_complete_command_without_arguments() {
        assert!(offer(&["init"], "").is_empty());
        assert!(offer(&["nonsense"], "").is_empty());
    }
}
