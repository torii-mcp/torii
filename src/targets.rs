use crate::audit;
use crate::config::{env_file, ConfigPaths, TargetPaths};
use crate::console::Table;
use crate::error::{Error, Result};
use crate::providers::registry::valid_name;
use crate::providers::{Provider, ProviderRegistry, TargetConfig, TargetIdentity, TargetMode};
use crate::target_access::{self, ActivationMode, TargetAuthorization};
use std::process::Stdio;

/// Optional identity knobs a human may set when adding a target.
#[derive(Debug, Default, Clone)]
pub struct IdentityOptions {
    /// Credential bucket; defaults to the target name (isolated by default).
    pub scope: Option<String>,
    /// Identity the session must carry (checked against the provider's probe).
    pub expect: Option<String>,
}

pub async fn add(
    paths: &ConfigPaths,
    tool: &str,
    name: &str,
    context: &str,
    identity_provider: &str,
    options: IdentityOptions,
) -> Result<()> {
    if !valid_name(name) {
        return Err(Error::InvalidArguments(format!(
            "invalid target name {name:?}"
        )));
    }
    if context.trim().is_empty() || context.chars().any(|c| matches!(c, '\r' | '\n')) {
        return Err(Error::InvalidArguments(
            "context cannot be empty or contain line breaks".into(),
        ));
    }
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    let mode = target_mode(&provider)?;
    if !matches!(
        mode,
        TargetMode::KubectlContext | TargetMode::HelmKubeContext
    ) {
        return Err(Error::InvalidArguments(format!(
            "provider tool {tool:?} does not bind targets to a kube context"
        )));
    }
    let identity_provider = validate_identity_provider(&registry, identity_provider)?;
    check_expect_probe(&identity_provider, &options)?;
    let destination = provider.paths.target(name);
    if destination.base().exists() {
        return Err(Error::InvalidArguments(format!(
            "target {name:?} already exists for provider tool {tool:?}"
        )));
    }
    validate_context(&provider, mode, context).await?;
    let config = TargetConfig {
        version: "1".into(),
        name: name.into(),
        context: Some(context.into()),
        region: None,
        identity: TargetIdentity {
            provider: identity_provider.config.tool.clone(),
            scope: options.scope,
            profile: None,
            expect: options.expect,
        },
    };
    write_target(&provider, name, &config)
}

/// Cria um alias cujo binding é o próprio balde de credenciais.
///
/// Não há context nem profile para validar: o que identifica o alias é o escopo
/// de credencial e, quando declarado, a identidade que aquelas credenciais
/// precisam carregar. O provider de identidade pode ser o próprio tool, que é o
/// arranjo normal, ou outro provider instalado sem targets.
pub fn add_credentials(
    paths: &ConfigPaths,
    tool: &str,
    name: &str,
    identity_provider: Option<&str>,
    options: IdentityOptions,
) -> Result<()> {
    if !valid_name(name) {
        return Err(Error::InvalidArguments(format!(
            "invalid target name {name:?}"
        )));
    }
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    require_mode(&provider, TargetMode::Credentials)?;
    let identity_provider = match identity_provider {
        Some(name) if name != provider.config.tool => validate_identity_provider(&registry, name)?
            .config
            .tool
            .clone(),
        // O padrão é o próprio tool: o alias autentica no balde dele mesmo.
        _ => provider.config.tool.clone(),
    };
    if identity_provider == provider.config.tool {
        check_expect_probe(&provider, &options)?;
    } else {
        let resolved = validate_identity_provider(&registry, &identity_provider)?;
        check_expect_probe(&resolved, &options)?;
    }
    let destination = provider.paths.target(name);
    if destination.base().exists() {
        return Err(Error::InvalidArguments(format!(
            "target {name:?} already exists for provider tool {tool:?}"
        )));
    }
    let config = TargetConfig {
        version: "1".into(),
        name: name.into(),
        context: None,
        region: None,
        identity: TargetIdentity {
            provider: identity_provider,
            scope: options.scope,
            profile: None,
            expect: options.expect,
        },
    };
    write_target(&provider, name, &config)
}

pub async fn add_aws_profile(
    paths: &ConfigPaths,
    tool: &str,
    name: &str,
    profile: &str,
    expected_account_id: &str,
    region: Option<&str>,
) -> Result<()> {
    if !valid_name(name) {
        return Err(Error::InvalidArguments(format!(
            "invalid target name {name:?}"
        )));
    }
    validate_profile(profile)?;
    validate_account_id(expected_account_id)?;
    if let Some(region) = region {
        validate_region(region)?;
    }
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    require_mode(&provider, TargetMode::AwsProfile)?;
    let destination = provider.paths.target(name);
    if destination.base().exists() {
        return Err(Error::InvalidArguments(format!(
            "target {name:?} already exists for provider tool {tool:?}"
        )));
    }
    let config = TargetConfig {
        version: "1".into(),
        name: name.into(),
        context: None,
        region: region.map(str::to_owned),
        identity: TargetIdentity {
            // aws_profile targets authenticate through their own tool.
            provider: provider.config.tool.clone(),
            // One bucket per profile: same profile shares a session, different
            // profiles stay isolated.
            scope: Some(profile.to_owned()),
            profile: Some(profile.into()),
            expect: Some(expected_account_id.into()),
        },
    };
    write_target(&provider, name, &config)
}

fn write_target(provider: &Provider, name: &str, config: &TargetConfig) -> Result<()> {
    std::fs::create_dir_all(provider.paths.targets_dir()).map_err(|source| Error::Write {
        path: provider.paths.targets_dir(),
        source,
    })?;
    let temp = tempfile::Builder::new()
        .prefix(".target-")
        .tempdir_in(provider.paths.targets_dir())
        .map_err(|source| Error::Write {
            path: provider.paths.targets_dir(),
            source,
        })?;
    let staged = TargetPaths::new(temp.path().to_path_buf());
    staged.ensure()?;
    let yaml = serde_yaml::to_string(config).map_err(|source| Error::Yaml {
        path: staged.config(),
        source,
    })?;
    std::fs::write(staged.config(), yaml).map_err(|source| Error::Write {
        path: staged.config(),
        source,
    })?;
    let destination = provider.paths.target(name);
    std::fs::rename(temp.path(), destination.base()).map_err(|source| Error::Write {
        path: destination.base().to_path_buf(),
        source,
    })?;
    Ok(())
}

fn validate_identity_provider(
    registry: &ProviderRegistry,
    tool: &str,
) -> Result<std::sync::Arc<Provider>> {
    let provider = registry
        .get(tool)
        .ok_or_else(|| {
            Error::InvalidArguments(format!(
                "identity provider tool {tool:?} is not installed; install the provider before adding this target"
            ))
        })?;
    // Mesma regra do registry: só o modo `credentials` autentica por escopo, sem
    // depender de um binding, e por isso pode servir de identity provider a outro.
    let scope_based = provider
        .config
        .targeting
        .as_ref()
        .is_some_and(|targeting| matches!(targeting.mode, TargetMode::Credentials));
    if provider.uses_targets() && !scope_based {
        return Err(Error::InvalidArguments(format!(
            "identity provider tool {tool:?} cannot require a target"
        )));
    }
    Ok(provider)
}

fn check_expect_probe(identity_provider: &Provider, options: &IdentityOptions) -> Result<()> {
    if options.expect.is_some() && identity_provider.config.auth.identity.is_none() {
        return Err(Error::InvalidArguments(format!(
            "--expect requires identity provider tool {:?} to declare an auth.identity probe",
            identity_provider.config.tool
        )));
    }
    Ok(())
}

pub fn list(paths: &ConfigPaths, tool: &str) -> Result<()> {
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    let mode = target_mode(&provider)?;
    // The binding column depends on the mode; credentials have no external
    // binding to show, so their table has no such column.
    let header: &[&'static str] = match mode {
        TargetMode::Credentials => &["TARGET", "EXPECTED IDENTITY", "SCOPE"],
        TargetMode::KubectlContext | TargetMode::HelmKubeContext => {
            &["TARGET", "CONTEXT", "IDENTITY PROVIDER", "SCOPE"]
        }
        TargetMode::AwsProfile => &["TARGET", "PROFILE", "EXPECTED IDENTITY", "SCOPE"],
    };
    let mut table = Table::new(header);
    for target in provider.targets.values() {
        let identity = &target.config.identity;
        let name = target.config.name.as_str();
        let scope = target.config.credential_scope();
        let expect = identity.expect.as_deref().unwrap_or("-");
        match mode {
            TargetMode::Credentials => table.row([name, expect, scope]),
            TargetMode::KubectlContext | TargetMode::HelmKubeContext => table.row([
                name,
                target.config.context.as_deref().expect("validated context"),
                identity.provider.as_str(),
                scope,
            ]),
            TargetMode::AwsProfile => table.row([
                name,
                identity.profile.as_deref().expect("validated profile"),
                expect,
                scope,
            ]),
        }
    }
    table.print();
    Ok(())
}

pub fn activate(
    paths: &ConfigPaths,
    tool: &str,
    name: &str,
    minutes: u32,
    add: bool,
) -> Result<Vec<TargetAuthorization>> {
    target_access::validate_duration(minutes)?;
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    if provider.target(name).is_none() {
        return Err(Error::InvalidArguments(format!(
            "unknown target {name:?} for provider tool {tool:?}"
        )));
    }
    let known = target_access::known_targets(&provider)?;
    let mode = if add {
        ActivationMode::Add
    } else {
        ActivationMode::Replace
    };
    let active = target_access::activate(
        &provider.paths.target_authorizations(),
        &provider.paths.target_authorizations_lock(),
        &known,
        name,
        audit::now_epoch(),
        minutes,
        mode,
    )?;
    audit::record(
        paths,
        &provider.config.name,
        if add {
            "target-access-added"
        } else {
            "target-access-replaced"
        },
        &audit::detail(name, &format!("{minutes}min active={}", active.len())),
    );
    Ok(active)
}

pub fn clear_authorizations(paths: &ConfigPaths, tool: &str) -> Result<()> {
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    target_access::clear(
        &provider.paths.target_authorizations(),
        &provider.paths.target_authorizations_lock(),
    )?;
    audit::record(
        paths,
        &provider.config.name,
        "target-access-cleared",
        &audit::detail("-", "all"),
    );
    Ok(())
}

pub fn status(paths: &ConfigPaths, tool: &str) -> Result<()> {
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    let known = target_access::known_targets(&provider)?;
    let now = audit::now_epoch();
    let snapshot = target_access::load(&provider.paths.target_authorizations(), &known, now)?;
    let mut table = Table::new(&["TARGET", "STATE", "EXPIRES", "REMAINING"]);
    table.tone_column(1);
    for target in provider.target_names() {
        if let Some(active) = snapshot
            .active
            .iter()
            .find(|authorization| authorization.target == target)
        {
            let remaining_minutes = active.expires_at.saturating_sub(now).div_ceil(60);
            table.row([
                target.to_string(),
                "active".into(),
                local_time(active.expires_at),
                format!("{remaining_minutes}min"),
            ]);
        } else {
            table.row([
                target.to_string(),
                "inactive".into(),
                "-".into(),
                "-".into(),
            ]);
        }
    }
    table.print();
    warn_if_multiple(&snapshot.active);
    Ok(())
}

/// An epoch in seconds as local date and time, to the minute.
fn local_time(epoch: u64) -> String {
    use chrono::{Local, TimeZone};
    i64::try_from(epoch)
        .ok()
        .and_then(|seconds| Local.timestamp_opt(seconds, 0).single())
        .map_or_else(
            || epoch.to_string(),
            |time| time.format("%Y-%m-%d %H:%M").to_string(),
        )
}

pub fn warn_if_multiple(active: &[TargetAuthorization]) {
    if active.len() <= 1 {
        return;
    }
    let names = active
        .iter()
        .map(|authorization| authorization.target.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    eprintln!(
        "WARNING: multiple targets are authorized ({names}). The agent may choose any of them for operations allowed by policy until they expire or are cleared."
    );
}

pub fn show(paths: &ConfigPaths, tool: &str, name: &str) -> Result<()> {
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    let target = provider.target(name).ok_or_else(|| {
        Error::InvalidArguments(format!(
            "unknown target {name:?} for provider tool {tool:?}"
        ))
    })?;
    let yaml = serde_yaml::to_string(&target.config).map_err(|source| Error::Yaml {
        path: target.paths.config(),
        source,
    })?;
    print!("{yaml}");
    Ok(())
}

pub fn remove(paths: &ConfigPaths, tool: &str, name: &str, force: bool) -> Result<()> {
    if !force {
        return Err(Error::InvalidArguments(
            "target removal requires --force".into(),
        ));
    }
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    let target = provider.target(name).ok_or_else(|| {
        Error::InvalidArguments(format!(
            "unknown target {name:?} for provider tool {tool:?}"
        ))
    })?;
    let metadata =
        std::fs::symlink_metadata(target.paths.base()).map_err(|source| Error::Read {
            path: target.paths.base().to_path_buf(),
            source,
        })?;
    if metadata.file_type().is_symlink() {
        return Err(Error::InvalidArguments(
            "refusing to remove a symlinked target directory".into(),
        ));
    }
    let expected = provider.paths.targets_dir().join(name);
    if target.paths.base() != expected {
        return Err(Error::InvalidArguments(
            "refusing to remove a target outside its provider".into(),
        ));
    }
    let known = target_access::known_targets(&provider)?;
    target_access::revoke(
        &provider.paths.target_authorizations(),
        &provider.paths.target_authorizations_lock(),
        &known,
        name,
        audit::now_epoch(),
    )?;
    audit::record(
        paths,
        &provider.config.name,
        "target-access-revoked",
        &audit::detail(name, "target-removed"),
    );
    std::fs::remove_dir_all(target.paths.base()).map_err(|source| Error::Write {
        path: target.paths.base().to_path_buf(),
        source,
    })?;
    Ok(())
}

/// Renames an alias in place: the directory moves with its policy, grants and
/// `.env`, and `target.yaml` takes the new name.
///
/// The credential bucket defaults to the alias name, so a target without an
/// explicit scope has it pinned to the old name: renaming never strands an
/// authenticated session. The lease is revoked instead of carried over; the
/// new alias starts inactive, like any alias the agent has not been granted.
pub fn rename(paths: &ConfigPaths, tool: &str, name: &str, new_name: &str) -> Result<()> {
    if !valid_name(new_name) {
        return Err(Error::InvalidArguments(format!(
            "invalid target name {new_name:?}"
        )));
    }
    if name == new_name {
        return Err(Error::InvalidArguments(format!(
            "target is already named {new_name:?}"
        )));
    }
    let registry = ProviderRegistry::load(paths)?;
    let provider = targeted_provider(&registry, tool)?;
    let target = provider.target(name).ok_or_else(|| {
        Error::InvalidArguments(format!(
            "unknown target {name:?} for provider tool {tool:?}"
        ))
    })?;
    let metadata =
        std::fs::symlink_metadata(target.paths.base()).map_err(|source| Error::Read {
            path: target.paths.base().to_path_buf(),
            source,
        })?;
    if metadata.file_type().is_symlink() {
        return Err(Error::InvalidArguments(
            "refusing to rename a symlinked target directory".into(),
        ));
    }
    if target.paths.base() != provider.paths.targets_dir().join(name) {
        return Err(Error::InvalidArguments(
            "refusing to rename a target outside its provider".into(),
        ));
    }
    let destination = provider.paths.target(new_name);
    if destination.base().exists() {
        return Err(Error::InvalidArguments(format!(
            "target {new_name:?} already exists for provider tool {tool:?}"
        )));
    }

    let mut config = target.config.clone();
    config.identity.scope = Some(config.credential_scope().to_owned());
    config.name = new_name.into();
    let yaml = serde_yaml::to_string(&config).map_err(|source| Error::Yaml {
        path: destination.config(),
        source,
    })?;

    let known = target_access::known_targets(&provider)?;
    target_access::revoke(
        &provider.paths.target_authorizations(),
        &provider.paths.target_authorizations_lock(),
        &known,
        name,
        audit::now_epoch(),
    )?;
    audit::record(
        paths,
        &provider.config.name,
        "target-access-revoked",
        &audit::detail(name, "target-renamed"),
    );
    std::fs::rename(target.paths.base(), destination.base()).map_err(|source| Error::Write {
        path: destination.base().to_path_buf(),
        source,
    })?;
    // The registry refuses a directory whose name differs from `target.yaml`,
    // so a failed rewrite puts the directory back rather than leave the whole
    // provider unloadable.
    if let Err(error) = replace_file(&destination, &yaml) {
        let _ = std::fs::rename(destination.base(), target.paths.base());
        return Err(error);
    }
    audit::record(
        paths,
        &provider.config.name,
        "target-renamed",
        &audit::detail(name, new_name),
    );
    Ok(())
}

fn replace_file(target: &TargetPaths, contents: &str) -> Result<()> {
    let write_error = |source| Error::Write {
        path: target.config(),
        source,
    };
    let mut staged = tempfile::NamedTempFile::new_in(target.base()).map_err(write_error)?;
    std::io::Write::write_all(&mut staged, contents.as_bytes()).map_err(write_error)?;
    staged
        .persist(target.config())
        .map_err(|error| write_error(error.error))?;
    Ok(())
}

fn targeted_provider(registry: &ProviderRegistry, tool: &str) -> Result<std::sync::Arc<Provider>> {
    let provider = registry
        .get(tool)
        .ok_or_else(|| Error::ProviderNotFound(tool.into()))?;
    if !provider.uses_targets() {
        return Err(Error::InvalidArguments(format!(
            "provider tool {tool:?} is not target-aware"
        )));
    }
    Ok(provider)
}

fn require_mode(provider: &Provider, expected: TargetMode) -> Result<()> {
    if target_mode(provider)? != expected {
        return Err(Error::InvalidArguments(format!(
            "provider tool {:?} does not use target mode {:?}",
            provider.config.tool, expected
        )));
    }
    Ok(())
}

fn target_mode(provider: &Provider) -> Result<TargetMode> {
    provider
        .config
        .targeting
        .as_ref()
        .map(|targeting| targeting.mode)
        .ok_or_else(|| {
            Error::InvalidArguments(format!(
                "provider tool {:?} is not target-aware",
                provider.config.tool
            ))
        })
}

fn validate_profile(profile: &str) -> Result<()> {
    if profile.trim().is_empty() || profile.chars().any(|c| matches!(c, '\r' | '\n')) {
        return Err(Error::InvalidArguments(
            "profile cannot be empty or contain line breaks".into(),
        ));
    }
    Ok(())
}

fn validate_account_id(account_id: &str) -> Result<()> {
    if account_id.len() != 12 || !account_id.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(Error::InvalidArguments(
            "account ID must contain exactly 12 ASCII digits".into(),
        ));
    }
    Ok(())
}

fn validate_region(region: &str) -> Result<()> {
    if region.trim().is_empty() || region.chars().any(|c| matches!(c, '\r' | '\n')) {
        return Err(Error::InvalidArguments(
            "region cannot be empty or contain line breaks".into(),
        ));
    }
    Ok(())
}

/// Confirms the context exists in the kubeconfig the provider will read.
///
/// Helm has no command that lists contexts without contacting a cluster, so a
/// Helm target is checked with `kubectl`, which reads the same kubeconfig under
/// the same `.env`. The provider's `args_prefix` belongs to its own CLI and is
/// not forwarded to `kubectl`.
async fn validate_context(provider: &Provider, mode: TargetMode, context: &str) -> Result<()> {
    let (command, prefix): (&str, &[String]) = match mode {
        TargetMode::KubectlContext => (&provider.config.command, &provider.config.args_prefix),
        TargetMode::HelmKubeContext => ("kubectl", &[]),
        _ => unreachable!("only kube context modes are validated here"),
    };
    let args = vec![
        "config".to_string(),
        "get-contexts".to_string(),
        context.to_string(),
        "-o".to_string(),
        "name".to_string(),
    ];
    let persistent_env = env_file::load(
        &provider
            .paths
            .base()
            .join(&provider.config.environment.file),
    )?;
    let program = crate::runtime::program::resolve(command)?;
    let mut child = tokio::process::Command::new(program);
    child
        .args(prefix)
        .args(&args)
        .envs(persistent_env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let output = child.output().await.map_err(|source| Error::Spawn {
        program: command.to_string(),
        source,
    })?;
    let found = output.status.success()
        && String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|candidate| candidate.trim() == context);
    if !found {
        return Err(Error::InvalidArguments(format!(
            "kube context {context:?} was not found in the kubeconfig"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[tokio::test]
    async fn add_aws_profile_writes_a_self_managed_target_binding() {
        let temp = tempfile::TempDir::new().unwrap();
        let paths = ConfigPaths::new(temp.path().to_path_buf());
        let provider = paths.provider("aws-profile");
        provider.ensure().unwrap();
        fs::write(
            provider.config(),
            "version: '1'\nname: aws-profile\ntool: aws_profile\ndescription: AWS profile target test provider\ncommand: aws\ntargeting: { mode: aws_profile }\nauth: { strategy: inherited, identity: { command: aws, args: [sts, get-caller-identity], field: Account }, profile_env: AWS_PROFILE }\nenvironment: { file: .env }\n",
        )
        .unwrap();
        fs::write(provider.rules(), "version: '1.0'\ndeny: []\naccept: []\n").unwrap();

        add_aws_profile(
            &paths,
            "aws_profile",
            "prod",
            "production-sso",
            "123456789012",
            Some("sa-east-1"),
        )
        .await
        .unwrap();

        let registry = ProviderRegistry::load(&paths).unwrap();
        let target = registry.get("aws_profile").unwrap().target("prod").unwrap();
        assert_eq!(target.config.version, "1");
        assert_eq!(
            target.config.identity.profile.as_deref(),
            Some("production-sso")
        );
        assert_eq!(
            target.config.identity.expect.as_deref(),
            Some("123456789012")
        );
        // Profile-based targets bucket their session by profile name.
        assert_eq!(target.config.credential_scope(), "production-sso");
        assert_eq!(target.config.region.as_deref(), Some("sa-east-1"));
        assert_eq!(target.config.identity.provider, "aws_profile");
    }

    #[tokio::test]
    async fn activate_add_and_clear_touch_only_target_authorizations() {
        let temp = tempfile::TempDir::new().unwrap();
        let paths = ConfigPaths::new(temp.path().to_path_buf());
        let provider = paths.provider("aws-profile");
        provider.ensure().unwrap();
        fs::write(
            provider.config(),
            "version: '1'\nname: aws-profile\ntool: aws_profile\ndescription: AWS profile target test provider\ncommand: aws\ntargeting: { mode: aws_profile }\nauth: { strategy: inherited, identity: { command: aws, args: [sts, get-caller-identity], field: Account }, profile_env: AWS_PROFILE }\nenvironment: { file: .env }\n",
        )
        .unwrap();
        fs::write(provider.rules(), "version: '1.0'\ndeny: []\naccept: []\n").unwrap();
        add_aws_profile(
            &paths,
            "aws_profile",
            "dev",
            "development-sso",
            "111122223333",
            None,
        )
        .await
        .unwrap();
        add_aws_profile(
            &paths,
            "aws_profile",
            "prod",
            "production-sso",
            "999900001111",
            Some("sa-east-1"),
        )
        .await
        .unwrap();

        let prod = provider.target("prod");
        fs::write(prod.env(), "PAGER=\n").unwrap();
        fs::write(prod.grants(), "preserved grant bytes").unwrap();
        let preserved = [prod.config(), prod.env(), prod.grants()]
            .map(|path| (path.clone(), fs::read(path).unwrap()));

        let active = activate(&paths, "aws_profile", "dev", 30, false).unwrap();
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].target, "dev");
        let active = activate(&paths, "aws_profile", "prod", 15, true).unwrap();
        assert_eq!(
            active
                .iter()
                .map(|authorization| authorization.target.as_str())
                .collect::<Vec<_>>(),
            ["dev", "prod"]
        );

        remove(&paths, "aws_profile", "dev", true).unwrap();
        assert!(!provider.target("dev").base().exists());
        let registry = ProviderRegistry::load(&paths).unwrap();
        let provider_after_remove = registry.get("aws_profile").unwrap();
        let known = target_access::known_targets(&provider_after_remove).unwrap();
        let active_after_remove = target_access::load(
            &provider_after_remove.paths.target_authorizations(),
            &known,
            audit::now_epoch(),
        )
        .unwrap()
        .active;
        assert_eq!(active_after_remove.len(), 1);
        assert_eq!(active_after_remove[0].target, "prod");

        clear_authorizations(&paths, "aws_profile").unwrap();
        let registry = ProviderRegistry::load(&paths).unwrap();
        let provider = registry.get("aws_profile").unwrap();
        let known = target_access::known_targets(&provider).unwrap();
        assert!(target_access::load(
            &provider.paths.target_authorizations(),
            &known,
            audit::now_epoch()
        )
        .unwrap()
        .active
        .is_empty());
        for (path, expected) in preserved {
            assert_eq!(fs::read(path).unwrap(), expected);
        }
    }

    #[test]
    fn rename_keeps_state_pins_the_session_bucket_and_revokes_the_lease() {
        let temp = tempfile::TempDir::new().unwrap();
        let paths = ConfigPaths::new(temp.path().to_path_buf());
        let provider = paths.provider("vault");
        provider.ensure().unwrap();
        fs::write(
            provider.config(),
            "version: '1'\nname: vault\ntool: vault\ndescription: test\ncommand: vault\ntargeting: { mode: credentials }\nauth: { strategy: inherited }\n",
        )
        .unwrap();
        fs::write(provider.rules(), "version: '1.0'\ndeny: []\naccept: []\n").unwrap();
        add_credentials(&paths, "vault", "dev", None, IdentityOptions::default()).unwrap();
        add_credentials(&paths, "vault", "prd", None, IdentityOptions::default()).unwrap();
        let old = provider.target("dev");
        fs::write(
            old.rules(),
            "version: '1.0'\ndeny: ['secret']\naccept: []\n",
        )
        .unwrap();
        fs::write(old.grants(), "preserved grant bytes").unwrap();
        activate(&paths, "vault", "dev", 30, false).unwrap();

        assert!(rename(&paths, "vault", "dev", "prd").is_err());
        assert!(rename(&paths, "vault", "dev", "dev").is_err());
        assert!(rename(&paths, "vault", "dev", "../escape").is_err());
        assert!(rename(&paths, "vault", "missing", "other").is_err());

        rename(&paths, "vault", "dev", "billing_dev").unwrap();

        assert!(!old.base().exists());
        let renamed = provider.target("billing_dev");
        assert_eq!(
            fs::read(renamed.grants()).unwrap(),
            b"preserved grant bytes"
        );
        assert!(fs::read_to_string(renamed.rules())
            .unwrap()
            .contains("secret"));
        let registry = ProviderRegistry::load(&paths).unwrap();
        let provider = registry.get("vault").unwrap();
        let target = provider.target("billing_dev").unwrap();
        assert_eq!(target.config.name, "billing_dev");
        // The session bucket stays where `dev` authenticated it.
        assert_eq!(target.config.credential_scope(), "dev");
        let known = target_access::known_targets(&provider).unwrap();
        assert!(target_access::load(
            &provider.paths.target_authorizations(),
            &known,
            audit::now_epoch()
        )
        .unwrap()
        .active
        .is_empty());
    }
}
