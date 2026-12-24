//! Research workflow page: topics, per-stage agent settings, running stages,
//! live agent activity and the papers / ideas / experiment results they produce.

use axum::{
    Json,
    extract::{Query, State},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use super::{AppState, is_safe_token};
use crate::research::{self, AgentsConfig, Stage, StartOpts};

fn err(e: impl std::fmt::Display) -> Json<Value> {
    Json(json!({ "ok": false, "message": e.to_string() }))
}

fn topic_dir(app: &AppState, slug: &str) -> Option<PathBuf> {
    research::topic_dir(&app.project_dir, slug).ok()
}

// ── Agents ───────────────────────────────────────────────────────────────────

pub(super) async fn api_agents() -> Json<Value> {
    let config = AgentsConfig::load();
    let builtin = research::builtin_agents();
    let agents: Vec<Value> = config
        .all_agents()
        .into_iter()
        .map(|(name, spec)| {
            let bin = spec.command.first().cloned().unwrap_or_default();
            json!({
                "name": name,
                "format": spec.format,
                "command": spec.command,
                "installed": research::find_in_path(&bin).is_some(),
                "custom": config.agents.contains_key(&name) || !builtin.contains_key(&name),
            })
        })
        .collect();
    let stages: BTreeMap<&str, String> = Stage::ALL
        .iter()
        .map(|s| (s.key(), config.agent_for(*s)))
        .collect();
    Json(json!({
        "stages": stages,
        "agents": agents,
        "path": AgentsConfig::path().map(|p| p.display().to_string()).unwrap_or_default(),
    }))
}

#[derive(Deserialize)]
pub(super) struct AgentsReq {
    stages: BTreeMap<String, String>,
}

pub(super) async fn api_agents_save(Json(req): Json<AgentsReq>) -> Json<Value> {
    let mut config = AgentsConfig::load();
    let known = config.all_agents();
    for (stage, agent) in req.stages {
        if Stage::parse(&stage).is_none() {
            return err(format!("unknown stage {stage}"));
        }
        if !known.contains_key(&agent) {
            return err(format!("Unknown agent: {agent}"));
        }
        config.stages.insert(stage, agent);
    }
    match config.save() {
        Ok(()) => Json(json!({ "ok": true })),
        Err(e) => err(format!("{e:#}")),
    }
}

// ── Topics ───────────────────────────────────────────────────────────────────

pub(super) async fn api_topics(State(app): State<Arc<AppState>>) -> Json<Value> {
    Json(json!({
        "topics": research::list_topics(&app.project_dir),
        "root": research::research_root(&app.project_dir).display().to_string(),
    }))
}

#[derive(Deserialize)]
pub(super) struct NewReq {
    topic: String,
    #[serde(default)]
    constraints: String,
}

pub(super) async fn api_new(
    State(app): State<Arc<AppState>>,
    Json(req): Json<NewReq>,
) -> Json<Value> {
    match research::create_topic(&app.project_dir, &req.topic, &req.constraints) {
        Ok(slug) => Json(json!({ "ok": true, "slug": slug })),
        Err(e) => err(format!("{e:#}")),
    }
}

#[derive(Deserialize)]
pub(super) struct SlugQuery {
    slug: String,
}

/// The topic, its runs and everything the stages have written.
pub(super) async fn api_state(
    State(app): State<Arc<AppState>>,
    Query(q): Query<SlugQuery>,
) -> Json<Value> {
    let Some(dir) = topic_dir(&app, &q.slug) else {
        return err("bad topic");
    };
    let result = tokio::task::spawn_blocking(move || {
        research::load_topic(&dir).map(|t| {
            (
                t,
                research::artifacts(&dir),
                research::running_run(&dir),
                dir,
            )
        })
    })
    .await;
    match result {
        Ok(Ok((topic, artifacts, running, dir))) => Json(json!({
            "ok": true,
            "topic": topic,
            "artifacts": artifacts,
            "running": running,
            "dir": dir.display().to_string(),
        })),
        Ok(Err(e)) => err(format!("{e:#}")),
        Err(e) => err(e),
    }
}

// ── Running stages ───────────────────────────────────────────────────────────

#[derive(Deserialize)]
pub(super) struct StartReq {
    slug: String,
    stage: String,
    #[serde(default)]
    feedback: String,
    #[serde(default)]
    refine: bool,
}

pub(super) async fn api_start(
    State(app): State<Arc<AppState>>,
    Json(req): Json<StartReq>,
) -> Json<Value> {
    let Some(stage) = Stage::parse(&req.stage) else {
        return err("unknown stage");
    };
    if topic_dir(&app, &req.slug).is_none() {
        return err("bad topic");
    }
    let project = app.project_dir.clone();
    let result = tokio::task::spawn_blocking(move || {
        research::start(StartOpts {
            project: &project,
            slug: &req.slug,
            stage,
            feedback: &req.feedback,
            refine: req.refine,
        })
    })
    .await;
    match result {
        Ok(Ok(run)) => Json(json!({ "ok": true, "run": run })),
        Ok(Err(e)) => err(format!("{e:#}")),
        Err(e) => err(e),
    }
}

pub(super) async fn api_stop(
    State(app): State<Arc<AppState>>,
    Json(q): Json<SlugQuery>,
) -> Json<Value> {
    let Some(dir) = topic_dir(&app, &q.slug) else {
        return err("bad topic");
    };
    match research::stop(&dir) {
        Ok(()) => Json(json!({ "ok": true })),
        Err(e) => err(format!("{e:#}")),
    }
}

#[derive(Deserialize)]
pub(super) struct SelectReq {
    slug: String,
    candidate: String,
    #[serde(default)]
    note: String,
}

pub(super) async fn api_select(
    State(app): State<Arc<AppState>>,
    Json(req): Json<SelectReq>,
) -> Json<Value> {
    let Some(dir) = topic_dir(&app, &req.slug) else {
        return err("bad topic");
    };
    match research::select_candidate(&dir, &req.candidate, &req.note) {
        Ok(t) => Json(json!({ "ok": true, "selected": t.selected })),
        Err(e) => err(format!("{e:#}")),
    }
}

#[derive(Deserialize)]
pub(super) struct EventsQuery {
    slug: String,
    run: String,
    #[serde(default)]
    after: usize,
}

/// New agent events of a run since line `after` (the page polls this while a stage runs).
pub(super) async fn api_events(
    State(app): State<Arc<AppState>>,
    Query(q): Query<EventsQuery>,
) -> Json<Value> {
    let Some(dir) = topic_dir(&app, &q.slug) else {
        return err("bad topic");
    };
    if !is_safe_token(&q.run) {
        return err("bad run");
    }
    let (events, next) = research::read_events(&dir, &q.run, q.after);
    let running = research::running_run(&dir).as_deref() == Some(q.run.as_str());
    Json(json!({ "ok": true, "events": events, "next": next, "running": running }))
}

/// The exact prompt a run was given (useful when comparing agents).
pub(super) async fn api_prompt(
    State(app): State<Arc<AppState>>,
    Query(q): Query<EventsQuery>,
) -> Json<Value> {
    let Some(dir) = topic_dir(&app, &q.slug) else {
        return err("bad topic");
    };
    if !is_safe_token(&q.run) {
        return err("bad run");
    }
    match std::fs::read_to_string(dir.join(".yunpao").join(format!("{}.prompt.md", q.run))) {
        Ok(p) => Json(json!({ "ok": true, "prompt": p })),
        Err(e) => err(e),
    }
}
