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
