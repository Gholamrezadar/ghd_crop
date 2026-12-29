// Build as a Windows GUI-subsystem app so launching it (e.g. double-click or
// from the Start menu) does not pop up a console window. CLI runs started from
// an existing shell still inherit that terminal's stdout/stderr handles, so
// command-line output keeps working.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod cli;
mod core;

/// Routes command-line invocations to the shared core and otherwise launches the GUI.
fn main() -> anyhow::Result<()> {
    if let Some(args) = cli::parse()? {
        cli::run(args)
    } else {
        app::run().map_err(|error| anyhow::anyhow!(error.to_string()))
    }
}
