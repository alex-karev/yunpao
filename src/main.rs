use anyhow::Result;
mod cli;
use colored::Colorize;
use cliclack::outro_cancel;
use yunpao::i18n::tr;

/// Run the CLI and display errors without changing their source details.
fn main() -> Result<()> {
    // ssh runs us as its SSH_ASKPASS helper during a login from the web UI.
    if yunpao::gui::askpass_mode() {
        return Ok(());
    }
    yunpao::i18n::set_cli_language(yunpao::config::Global::read_language());
    if let Err(err) = cli::run() {
        let mut buff = format!("{}: {err}", tr("error").bold().red());
        err.chain().skip(1).for_each(|cause| {
            buff = format!("{buff}\n  -> {cause}");
        });
        outro_cancel(buff)?;
        std::process::exit(1);
    }
    Ok(())
}
