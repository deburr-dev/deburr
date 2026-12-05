//! The process boundary: the offline CLI receives only input, output and read-only ports.
use deburr_cli::{Command, USAGE};
use deburr_host::{Embedded, Filesystem, Workspace, open_plan_file};
use std::{
    env,
    io::{self, IsTerminal, Write},
    panic,
    process::ExitCode,
};

fn run() -> Result<u8, String> {
    let args = env::args_os()
        .skip(1)
        .map(|s| {
            s.into_string().map_err(|invalid| {
                format!("argument of {} bytes is not valid UTF-8", invalid.len())
            })
        })
        .collect::<Result<_, _>>()?;
    let command = deburr_cli::parse(args, io::stdin().lock())?;
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let color = stderr.is_terminal() && env::var_os("NO_COLOR").is_none();
    let status = match command {
        Command::Help => {
            writeln!(stdout, "{USAGE}").map_err(|e| e.to_string())?;
            0
        }
        Command::Version => {
            let packs = Embedded::load()?;
            writeln!(stdout, "deburr {}", env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
            deburr_cli::packs(&packs, &mut stdout)?;
            0
        }
        Command::Packs => {
            deburr_cli::packs(&Embedded::load()?, &mut stdout)?;
            0
        }
        Command::Explain(code) => {
            deburr_cli::explain(&code, &mut stdout)?;
            0
        }
        Command::Check(args) => {
            let packs = Embedded::load()?;
            if let Some(plan) = &args.plan {
                let rows = if plan.file == "-" {
                    deburr_cli::decode_plan(io::stdin().lock(), plan.environment.as_deref())
                } else {
                    let input = open_plan_file(&plan.file)?;
                    deburr_cli::decode_plan(input, plan.environment.as_deref())
                }?;
                let [root] = args.paths.as_slice() else {
                    return Err("Gripsack layout requires exactly one workspace root".into());
                };
                deburr_cli::check_plan(
                    &Workspace::open(root)?,
                    &packs,
                    rows,
                    &args,
                    &mut stdout,
                    &mut stderr,
                    color,
                )?
            } else {
                let fs = Filesystem::new()?;
                let layout = fs.layout(args.home.as_deref())?;
                deburr_cli::check(&fs, &packs, &layout, &args, &mut stdout, &mut stderr, color)?
            }
        }
    };
    stdout
        .flush()
        .and_then(|()| stderr.flush())
        .map_err(|e| format!("cannot flush report: {e}"))?;
    Ok(status)
}

fn main() -> ExitCode {
    // The default hook prints arbitrary panic payloads and, optionally, a backtrace.
    // Neither belongs in a public report or on a potentially secret-bearing failure path.
    panic::set_hook(Box::new(|_| {}));
    match panic::catch_unwind(run)
        .unwrap_or_else(|_| Err("DBR-I001: unexpected internal failure".into()))
    {
        Ok(status) => ExitCode::from(status),
        Err(reason) => {
            // Best effort: if the diagnostic stream is itself broken, still return incomplete.
            #[expect(
                clippy::let_underscore_must_use,
                reason = "stderr is the final diagnostic channel; its failure must still exit 2 without sending an error frame on stdout"
            )]
            let _ = writeln!(
                io::stderr().lock(),
                "deburr: {}",
                deburr_cli::safe_text(&reason)
            );
            ExitCode::from(deburr_cli::incomplete_status())
        }
    }
}
