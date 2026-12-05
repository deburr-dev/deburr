use crate::request;
use deburr_kernel::verdict::Sev;
use std::{collections::BTreeMap, io::Read};

pub enum Command {
    Help,
    Version,
    Packs,
    Explain(String),
    Check(CheckArgs),
}

pub struct CheckArgs {
    pub home: Option<String>,
    pub paths: Vec<String>,
    pub versions: BTreeMap<String, String>,
    pub json: bool,
    pub fail_on: Sev,
}

pub fn parse(args: Vec<String>, stdin: impl Read) -> Result<Command, String> {
    let mut args = args.into_iter();
    match args.next().as_deref() {
        Some("--help" | "-h") if args.next().is_none() => Ok(Command::Help),
        Some("--version" | "-V") if args.next().is_none() => Ok(Command::Version),
        Some("packs") if args.next().as_deref() == Some("list") && args.next().is_none() => {
            Ok(Command::Packs)
        }
        Some("explain") => {
            let code = args.next().ok_or("expected a rule code")?;
            if args.next().is_some() {
                return Err("explain accepts one rule code".into());
            }
            Ok(Command::Explain(code))
        }
        Some("check") => check_args(args, stdin),
        _ => Err("unknown or incomplete command; see deburr --help".into()),
    }
}

fn check_args(mut args: impl Iterator<Item = String>, stdin: impl Read) -> Result<Command, String> {
    let mut options = CheckArgs {
        home: None,
        paths: Vec::new(),
        versions: BTreeMap::new(),
        json: false,
        fail_on: Sev::Error,
    };
    let (mut saw_layout, mut request) = (false, false);
    while let Some(arg) = args.next() {
        if arg == "--" {
            options.paths.extend(args);
            break;
        }
        if !arg.starts_with('-') {
            options.paths.push(arg);
            continue;
        }
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
        let mut value = || {
            inline
                .map(str::to_owned)
                .or_else(|| args.next())
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag {
            "--request" if !request && value()? == "-" => request = true,
            "--layout" if !saw_layout => {
                saw_layout = true;
                let mode = value()?;
                options.home = if mode == "live" {
                    None
                } else {
                    Some(
                        mode.strip_prefix("home=")
                            .filter(|dir| !dir.is_empty())
                            .ok_or("layout must be live or home=DIR")?
                            .to_owned(),
                    )
                };
            }
            "--tool-version" => {
                let pair = value()?;
                let (id, version) = pair
                    .split_once('=')
                    .filter(|(id, _)| !id.is_empty())
                    .ok_or("expected TOOL=VERSION")?;
                if options.versions.insert(id.into(), version.into()).is_some() {
                    return Err("duplicate tool version".into());
                }
            }
            "--format" => {
                options.json = match value()?.as_str() {
                    "human" => false,
                    "json" | "json=v1" => true,
                    _ => return Err("unsupported format (expected human, json or json=v1)".into()),
                }
            }
            "--fail-on" => {
                options.fail_on = match value()?.as_str() {
                    "warning" => Sev::Warning,
                    "error" => Sev::Error,
                    _ => return Err("--fail-on accepts error or warning".into()),
                }
            }
            "--no-probe" | "--locked" if inline.is_none() => {} // No local loading or probing capability.
            "--help" | "-h" if inline.is_none() => return Ok(Command::Help),
            _ => return Err("unknown, repeated or invalid check option; see deburr --help".into()),
        }
    }
    if request {
        if saw_layout || !options.paths.is_empty() || !options.versions.is_empty() {
            return Err("--request conflicts with paths, --layout and --tool-version".into());
        }
        let decoded = request::decode(stdin)?;
        options.paths = decoded.paths;
        options.versions = decoded.tool_versions;
        options.home = decoded.layout.map(|v| v.home);
    } else if options.paths.is_empty() {
        options.paths.push(".".into());
    } else if options.paths.iter().any(String::is_empty) {
        return Err("empty input path".into());
    }
    Ok(Command::Check(options))
}
