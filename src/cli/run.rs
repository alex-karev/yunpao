use crate::cli::args::{Args, Commands, ServerCommands, SessionCommands};
use crate::cli::helpers::*;
use crate::cli::logger::{CliclackLogger, CliclackTheme};
use crate::cli::server_dialogs::{new_server_dialog, select_server_dialog};
use crate::cli::session_dialogs::{new_session_name_dialog, select_session_dialog};
use anyhow::{anyhow, Context, Result, bail, ensure};
use clap::Parser;
use cliclack::{confirm, intro, log::success, outro, outro_cancel, set_theme};
use colored::Colorize;
use log::LevelFilter;
use yunpao::ai;
use yunpao::config::{Global, Project};
use yunpao::ssh::{RemoteCommand, RemoteContext, clear_cache, interactive_ssh, ssh_copy_id};
use yunpao::gui;
use yunpao::i18n::{tr, tr_with};
use yunpao::tui::{self, TuiAction};

/// Start CLI application
pub fn run() -> Result<()> {
    // Set logging
    set_theme(CliclackTheme);
    let args = (std::env::args_os().len() > 1).then(Args::parse);
    let log_level = match args.as_ref().map_or(0, |args| args.verbose) {
        0 => LevelFilter::Info,
        1 => LevelFilter::Debug,
        _ => LevelFilter::Trace,
    };
    log::set_logger(&CliclackLogger)
        .map(|()| log::set_max_level(log_level))
        .unwrap();

    // A launch without arguments opens the desktop app on the main thread.
    let Some(Args { command, .. }) = args else {
        let config = Global::load()?;
        let project = Project::open_dashboard_workspace()?;
        return gui::open_desktop(&config, &project);
    };

    // These local commands also work outside an initialized SSH project.
    let command = match command {
        Commands::Archive { command } => return super::library::archive(command),
        Commands::Memory { command } => return super::library::memory(command),
        other => other,
    };

    // Load data
    let mut config = Global::load()?;
    log::debug!("Config: {:?}", &config);

    // Parse args
    match command {
        Commands::Archive { .. } | Commands::Memory { .. } => unreachable!(),
        /*
         * Core Features
         */
        Commands::Init => {
            println!(include_str!("../art.txt"));
            ensure!(
                !Project::exists(),
                "{}", tr("project-exists")
            );
            if let Some(why) = yunpao::ssh::too_broad_project_dir(&std::env::current_dir()?) {
                bail!("{why}");
            }
            if let Some(warn) = yunpao::ssh::junk_project_dir(&std::env::current_dir()?) {
                log::warn!("{warn}");
            }
            Project::init()?;
            success(tr("project-initialized"))?;
            if confirm(tr("edit-now")).interact()? {
                edit::edit_file(Project::get_path()?)?;
            }
            outro(tr("done"))?;
        }

        Commands::Push => {
            intro(tr("upload"))?;
            let project = get_project()?;
            let context = RemoteContext::new(&config, &project)?;
            context.push()?;
            outro(tr("done"))?;
        }

        Commands::Pull => {
            intro(tr("fetch"))?;
            let project = get_project()?;
            let context = RemoteContext::new(&config, &project)?;
            for (status, artifact) in context.pull() {
                if status {
                    log::info!("{}", tr_with("pulled", &[("artifact", &artifact)]));
                } else {
                    log::error!("{}", tr_with("pull-error", &[("artifact", &artifact)]));
                }
            }
            outro(tr("done"))?;
        }

        Commands::Run {
            action,
            watch,
            force,
            no_sync,
            args,
        } => {
            intro(tr_with("running", &[("name", &action)]))?;
            let mut project = get_project()?;
            let context = RemoteContext::new(&config, &project)?;
            let session = get_session_mut(&mut project)?;
            if no_sync {
                log::warn!("{}", tr("skip-upload"));
            }
            if !force && !confirm_same_action(session, &context, action.as_str())? {
                bail!("{}", tr("action-cancelled"));
            }
            let args_str = parse_args(args);
            let typed = format!("{} {}", project.actions.get(&action).cloned().unwrap_or_default(), args_str.clone().unwrap_or_default());
            let (pid, run_id) = context.run_tracked(
                &mut project,
                RemoteCommand::Action(&action),
                !no_sync,
                args_str,
            )?;
            record_in_history(&config, &project, &action, typed.trim(), &pid, &run_id);
            success(tr_with("started", &[("pid", &pid)]))?;
            if watch {
                watch_logs(&context, &action)?;
            } else {
                outro(tr("done"))?;
            }
        }

        Commands::Logs { action, watch } => {
            intro(tr_with("reading-logs", &[("name", &action)]))?;
            let project = get_project()?;
            let context = RemoteContext::new(&config, &project)?;
            if watch {
                watch_logs(&context, &action)?;
            } else {
                context.logs(&action)?;
                outro(tr("end"))?;
            }
        }

        Commands::Watch { action } => {
            intro(tr_with("watching", &[("name", &action)]))?;
            let project = get_project()?;
            let context = RemoteContext::new(&config, &project)?;
            watch_logs(&context, &action)?;
        }

        Commands::Kill { action } => {
            intro(tr_with("stopping", &[("name", &action)]).red())?;
            let mut project = get_project()?;
            let context = RemoteContext::new(&config, &project)?;
            let session = get_session_mut(&mut project)?;
            let pid = session
                .tasks
                .get(&action)
                .context(tr_with("task-not-running", &[("name", &action)]))?;
            if context.check_pid(pid)? {
                log::info!("{}", tr_with("killing", &[("pid", pid)]));
                context.kill(pid)?;
                session.tasks.remove(&action);
                project.state.save()?;
                outro(tr("done"))?;
            } else {
                outro_cancel(tr("not-running"))?;
            }
        }

        Commands::Exec {
            command,
            watch,
            force,
            no_sync,
            args,
        } => {
            intro(tr_with("running", &[("name", &command)]))?;
            let mut project = get_project()?;
            let context = RemoteContext::new(&config, &project)?;
            let session = get_session_mut(&mut project)?;
            if no_sync {
                log::warn!("{}", tr("skip-upload"));
            }
            let action = command.split(" ").next().context(tr("empty-command"))?;
            if !force && !confirm_same_action(session, &context, action)? {
                bail!("{}", tr("action-cancelled"));
            }
            let args_str = parse_args(args);
            let typed = format!("{command} {}", args_str.clone().unwrap_or_default());
            let (pid, run_id) = context.run_tracked(
                &mut project,
                RemoteCommand::Exec(&command),
                !no_sync,
                args_str,
            )?;
            record_in_history(&config, &project, action, typed.trim(), &pid, &run_id);
            success(tr_with("started", &[("pid", &pid)]))?;
            log::info!("{}", tr_with("action-id", &[("action", &action.bold().blue().to_string())]));
            if watch {
                watch_logs(&context, &action.to_string())?;
            } else {
                outro(tr("done"))?;
            }
        }

        Commands::Clear { yes } => {
            intro(tr("deleting-session-cache").red())?;
            if yes
                || confirm(tr("confirm-session-cache"))
                    .interact()?
            {
                let project = get_project()?;
                let context = RemoteContext::new(&config, &project)?;
                context.clear()?;
                outro(tr("done"))?;
            } else {
                bail!("{}", tr("action-cancelled"));
            }
        }

        Commands::Ask { request, yes } => {
            intro("Yunpao AI")?;
            let project = Project::load().ok();
            let ctx = ai::AiContext {
                servers: config
                    .servers
                    .values()
                    .flat_map(|s| s.aliases.clone())
                    .collect(),
                actions: project
                    .as_ref()
                    .map(|p| p.actions.keys().cloned().collect())
                    .unwrap_or_default(),
                current_session: project
                    .as_ref()
                    .and_then(|p| p.state.current_session())
                    .map(|s| s.name.clone()),
            };
            let spinner = cliclack::spinner();
            spinner.start(tr("thinking"));
            let result = ai::ask(&request, &ctx);
            spinner.stop("");
            let (explanation, command_opt) = result?;
            match command_opt {
                None => {
                    outro_cancel(explanation)?;
                }
                Some(command) => {
                    cliclack::log::info(format!("{explanation}"))?;
                    cliclack::log::info(tr_with("suggested-command", &[("command", &command.bold().blue().to_string())]))?;
                    if yes || confirm(tr("run-command")).interact()? {
                        let stripped = command.trim_start_matches("yunpao").trim();
                        let args = shlex::split(stripped)
                            .ok_or_else(|| anyhow!("{}", tr("parse-command")))?;
                        let exe = std::env::current_exe()?;
                        std::process::Command::new(exe).args(&args).status()?;
                        outro(tr("done"))?;
                    } else {
                        outro_cancel(tr("cancelled"))?;
                    }
                }
            }
        }

        Commands::Tui => {
            let project = get_project()?;
            match tui::run(&config, &project.state)? {
                TuiAction::Quit | TuiAction::None => {}
                TuiAction::SwitchSession(id) => {
                    let mut state = project.state.clone();
                    state.switch_session(&id)?;
                    let session = state.current_session().unwrap();
                    println!("{}", tr_with("switched", &[("name", &session.name.bold().to_string())]));
                }
                TuiAction::WatchLogs { session_id, action } => {
                    let mut watch_project = Project::load()?;
                    if watch_project.state.current_session().map(|s| s.id.clone()).as_deref() != Some(&session_id) {
                        watch_project.state.switch_session(&session_id)?;
                    }
                    let context = RemoteContext::new(&config, &watch_project)?;
                    watch_logs(&context, &action)?;
                }
            }
        }

        Commands::Ui { port, no_open } => {
            let project = Project::open_dashboard_workspace()?;
            println!("\n  {}", tr("starting-ui"));
            gui::serve(&config, &project, port, !no_open)?;
        }

        Commands::SSH => {
            intro(tr("interactive-ssh"))?;
            let project = get_project()?;
            let context = RemoteContext::new(&config, &project)?;
            context.ssh()?;
            outro(tr("disconnected"))?;
        }

        Commands::Edit { global } => {
            if global {
                intro(tr("edit-global"))?;
                if !Global::exists() {
                    config.save()?;
                }
                edit::edit_file(Global::get_path()?)?;
            } else {
                intro(tr("edit-project"))?;
                let _ = get_project()?;
                edit::edit_file(Project::get_path()?)?;
            }
            outro(tr("done"))?;
        }

        /*
         * Server Managment
         */
        Commands::Server { command } => match command {
            ServerCommands::List => {
                intro(tr("servers"))?;
                let mut n_servers = 0;
                for server in config.servers.values() {
                    n_servers += 1;
                    println!("{}: {}", server.id.bold().blue(), server.aliases.join(", "));
                }
                outro(tr_with("total-servers", &[("count", &n_servers.to_string())]))?;
            }

            ServerCommands::New {
                host,
                alias,
                identity,
                env,
                yes,
            } => {
                intro(tr("new-server"))?;
                let server = new_server_dialog(host, alias, identity, env, yes)?;
                config.add_server(server)?;
                log::info!("{}", tr("global-updated"));
                outro(tr("done"))?;
            }

            ServerCommands::Delete { name, yes } => {
                intro(tr("delete-server").red())?;
                let server_id = {
                    let server = select_server_dialog(&config, name)?;
                    if yes
                        || confirm(tr_with(
                            "confirm-delete-server",
                            &[("name", &server.aliases.join(", ")), ("id", &server.id)],
                        ))
                        .interact()?
                    {
                        Some(server.id.clone())
                    } else {
                        None
                    }
                };
                if let Some(id) = server_id {
                    config.delete_server(&id)?;
                    log::info!("{}", tr("global-updated"));
                    outro(tr("done"))?;
                } else {
                    bail!("{}", tr("action-cancelled"));
                }
            }

            ServerCommands::Clear { name, yes } => {
                intro(tr("deleting-server-cache").red())?;
                let query = get_session_server(name);
                let server = select_server_dialog(&config, query)?;
                if yes
                    || confirm(tr_with(
                        "confirm-server-cache",
                        &[("name", &server.aliases.join(", ")), ("id", &server.id)],
                    ))
                    .interact()?
                {
                    clear_cache(&server)?;
                    outro(tr("done"))?;
                } else {
                    bail!("{}", tr("action-cancelled"));
                }
            }

            ServerCommands::SSH { name } => {
                intro(tr("interactive-ssh"))?;
                let query = get_session_server(name);
                let server = select_server_dialog(&config, query)?;
                interactive_ssh(&server)?;
                outro(tr("disconnected"))?;
            }

            ServerCommands::CopyId { name } => {
                intro(tr("upload-identity"))?;
                let query = get_session_server(name);
                let server = select_server_dialog(&config, query)?;
                ssh_copy_id(&server)?;
                outro(tr("done"))?;
            }
        },

        /*
         * Session Managment
         */
        Commands::Session { command } => {
            let project = get_project()?;
            let mut state = project.state;
            match command {
                SessionCommands::List => {
                    intro(tr("sessions"))?;
                    let mut n_sessions = 0;
                    let current_session = state.current_session();
                    for session in state.list_sessions() {
                        n_sessions += 1;
                        let is_current =
                            current_session.is_some() && current_session.unwrap().id == session.id;
                        let label = if is_current { format!(" {}", tr("current")) } else { String::new() };
                        println!(
                            "{}: {}{} [{}]",
                            session.id.bold().blue(),
                            session.name,
                            label.bold().green(),
                            session.created_at_str().italic().dimmed()
                        );
                    }
                    outro(tr_with("total-sessions", &[("count", &n_sessions.to_string())]))?;
                }

                SessionCommands::New { name, server, yes } => {
                    intro(tr("new-session"))?;
                    let name = new_session_name_dialog(name, yes)?;
                    let server_id = if !yes && server.is_none() {
                        select_server_dialog(&config, server)?.id.clone()
                    } else {
                        config.find_server(&server.unwrap())?.id.clone()
                    };
                    state.new_session(&server_id, name.as_ref())?;
                    let current_session = state.current_session().unwrap();
                    log::info!("{}", tr("state-updated"));
                    log::info!("{}", tr_with("switched", &[("name", &current_session.name.bold().to_string())]));
                    outro(tr("done"))?;
                }

                SessionCommands::Switch { name } => {
                    intro(tr("switching-session"))?;
                    let session_id = select_session_dialog(&state, name)?.id.clone();
                    state.switch_session(&session_id)?;
                    let session = state.current_session().unwrap();
                    outro(tr_with(
                        "switched-date",
                        &[("name", &session.name.bold().to_string()), ("date", &session.created_at_str().dimmed().to_string())],
                    ))?;
                }

                SessionCommands::Delete { name, yes } => {
                    intro(tr("deleting-session").red())?;
                    let session_id = {
                        let session = select_session_dialog(&state, name)?;
                        if yes
                            || confirm(tr_with("confirm-delete-session", &[("name", &session.name)]))
                            .interact()?
                        {
                            Some(session.id.clone())
                        } else {
                            None
                        }
                    };
                    if let Some(id) = session_id {
                        state.delete_session(&id)?;
                        log::info!("{}", tr("state-updated"));
                        outro(tr("done"))?;
                    } else {
                        bail!("{}", tr("action-cancelled"));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Terminal runs go into the same history as the web page's (best effort).
fn record_in_history(config: &Global, project: &Project, name: &str, command: &str, pid: &str, run_id: &str) {
    let Some(session) = project.state.current_session() else { return };
    let label = config
        .servers
        .get(&session.server)
        .map(|s| s.aliases.iter().find(|a| !a.contains('@')).cloned().unwrap_or_else(|| format!("{}@{}", s.user, s.host)))
        .unwrap_or_default();
    yunpao::gui::record_cli_run(&project.id, &session.server, &label, &session.id, name, command, pid, run_id);
}
