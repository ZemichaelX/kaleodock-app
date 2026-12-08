// No console window: the watchdog runs in the background and at sign-in.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match kaleo_watchdog::parse(&args) {
        Ok(command) => command,
        Err(err) => {
            eprintln!("{}", err.0);
            return ExitCode::from(2);
        }
    };
    #[cfg(windows)]
    {
        kaleo_watchdog::run::execute(command)
    }
    #[cfg(not(windows))]
    {
        eprintln!("kaleo-watchdog only runs on Windows ({command:?})");
        ExitCode::from(2)
    }
}
