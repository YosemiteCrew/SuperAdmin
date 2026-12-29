use std::{
    env, io,
    process::{self, Command, ExitStatus},
};

fn spawn_error(error: io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "ENOENT".into(),
        io::ErrorKind::PermissionDenied => "EACCES".into(),
        io::ErrorKind::ArgumentListTooLong => "E2BIG".into(),
        io::ErrorKind::ExecutableFileBusy => "ETXTBSY".into(),
        io::ErrorKind::NotADirectory => "ENOTDIR".into(),
        io::ErrorKind::OutOfMemory => "ENOMEM".into(),
        io::ErrorKind::WouldBlock => "EAGAIN".into(),
        _ => error.to_string(),
    }
}

#[cfg(unix)]
fn signal_name(status: ExitStatus) -> Option<String> {
    use std::os::unix::process::ExitStatusExt;

    let signal = status.signal()?;
    match signal {
        9 => Some("SIGKILL".into()),
        15 => Some("SIGTERM".into()),
        _ => {
            // ExitStatus includes the platform's signal mnemonic in parentheses.
            let description = status.to_string();
            Some(
                description
                    .split_once('(')
                    .and_then(|(_, rest)| rest.split_once(')'))
                    .map_or_else(|| signal.to_string(), |(name, _)| name.to_owned()),
            )
        }
    }
}

fn report(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    if let Some(name) = signal_name(status) {
        eprintln!("\n❌ jest was terminated by {name}. Reporting a failed run.\n");
        return 1;
    }
    status.code().unwrap_or(1)
}

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let targeted = args.iter().any(|arg| {
        let bytes = arg.as_encoded_bytes();
        bytes.starts_with(b"--testPathPattern")
            || bytes.starts_with(b"--testRegex")
            || arg == "--watchAll"
    });
    if env::var_os("CI").as_deref() != Some("true".as_ref()) && !targeted {
        eprintln!(
            "\n❌ Full test suite run blocked. Pass --testPathPatterns=<file> to target tests.\n   Use test:ci or test:coverage scripts for full-suite CI runs.\n"
        );
        process::exit(1);
    }
    let code = match Command::new("jest").args(args).status() {
        Ok(status) => report(status),
        Err(error) => {
            eprintln!(
                "\n❌ Could not start jest: spawn jest {}\n",
                spawn_error(error)
            );
            1
        }
    };
    process::exit(code);
}
