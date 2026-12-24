use anyhow::{Context, Result, ensure};
use cliclack::{confirm, outro};
use colored::Colorize;
use yunpao::config::Project;
use yunpao::i18n::{tr, tr_with};
use yunpao::ssh::RemoteContext;
use yunpao::storage::Session;

pub fn get_project() -> Result<Project> {
    ensure!(
        Project::exists(),
        "{}", tr("project-required")
    );
    Ok(Project::load()?)
}

pub fn get_session<'a>(project: &'a Project) -> Result<&'a Session> {
    project
        .state
        .current_session()
        .context(tr("session-required"))
}

pub fn get_session_mut<'a>(project: &'a mut Project) -> Result<&'a mut Session> {
    project
        .state
        .current_session_mut()
        .context(tr("session-required"))
}

pub fn get_session_server(name: Option<String>) -> Option<String> {
    if name.is_none()
        && let Some(project) = get_project().ok()
        && let Some(session) = get_session(&project).ok()
    {
        Some(session.server.clone())
    } else {
        name
    }
}

pub fn watch_logs(context: &RemoteContext, action: &String) -> Result<()> {
    log::info!("{}", tr_with("watch-detach", &[("key", &"Ctrl+C".bold().blue().to_string())]));
    context.watch(&action)?;
    println!("\n");
    log::info!("{}", tr_with("detached", &[("action", &action.bold().blue().to_string())]));
    outro(tr("end"))?;
    Ok(())
}

pub fn confirm_same_action(
    session: &Session,
    context: &RemoteContext,
    action: &str,
) -> Result<bool> {
    if let Some(pid) = session.tasks.get(action)
        && context.check_pid(pid)?
    {
        Ok(confirm(tr_with("confirm-existing-action", &[("name", action), ("pid", pid)]))
        .interact()?)
    } else {
        Ok(true)
    }
}

pub fn parse_args(args: Vec<String>) -> Option<String> {
    if args.len() > 0 {
        Some(args.join(" "))
    } else {
        None
    }
}
