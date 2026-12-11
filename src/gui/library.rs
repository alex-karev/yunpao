use super::AppState;
use crate::{archive, memory};
use anyhow::Result;
use axum::{
    Json,
    extract::{Query, State},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;

// Copying/checksumming a large experiment must not block dashboard polling.
async fn blocking(f: impl FnOnce() -> Result<Value> + Send + 'static) -> Json<Value> {
    let result = tokio::task::spawn_blocking(f).await;
    Json(match result {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => json!({"ok":false,"message":format!("{e:#}")}),
        Err(e) => json!({"ok":false,"message":e.to_string()}),
    })
}

#[derive(Deserialize)]
pub(super) struct Search {
    topic: Option<String>,
    #[serde(default)]
    q: String,
}

#[derive(Deserialize)]
pub(super) struct Run {
    slug: String,
    run: String,
}

pub(super) async fn archives(
    State(app): State<Arc<AppState>>,
    Query(s): Query<Search>,
) -> Json<Value> {
    blocking(move || {
        Ok(json!({"ok":true,"items":archive::list(&app.project_dir, s.topic.as_deref(), &s.q)?}))
    })
    .await
}

pub(super) async fn archive_detail(
    State(app): State<Arc<AppState>>,
    Query(r): Query<Run>,
) -> Json<Value> {
    blocking(move || {
        let a = archive::show(&app.project_dir, &r.slug, &r.run)?;
        let report = archive::report(&app.project_dir, &r.slug, &r.run)?;
        Ok(json!({"ok":true,"archive":a,"report":report}))
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct Save {
    slug: String,
    run: String,
    #[serde(default)]
    lesson: String,
    #[serde(default)]
    tags: Vec<String>,
}

pub(super) async fn save_archive(
    State(app): State<Arc<AppState>>,
    Json(r): Json<Save>,
) -> Json<Value> {
    blocking(move || Ok(json!({"ok":true,"archive":archive::save(&app.project_dir, &r.slug, &r.run, &r.lesson, &r.tags)?.summary}))).await
}

pub(super) async fn verify(State(app): State<Arc<AppState>>, Json(r): Json<Run>) -> Json<Value> {
    blocking(move || {
        Ok(json!({"ok":true,"verified_files":archive::verify(&app.project_dir, &r.slug, &r.run)?}))
    })
    .await
}

pub(super) async fn notes(Query(s): Query<Search>) -> Json<Value> {
    blocking(move || Ok(json!({"ok":true,"items":memory::list(&memory::home()?, &s.q)?}))).await
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(super) enum Change {
    Add {
        title: String,
        text: String,
        #[serde(default)]
        tags: Vec<String>,
    },
    Edit {
        id: String,
        title: String,
        text: String,
        #[serde(default)]
        tags: Vec<String>,
    },
    Promote {
        slug: String,
        run: String,
    },
    Remove {
        id: String,
    },
}

pub(super) async fn write_note(
    State(app): State<Arc<AppState>>,
    Json(req): Json<Change>,
) -> Json<Value> {
    blocking(move || {
        let root = memory::home()?;
        let note = match req {
            Change::Add { title, text, tags } => memory::add(&root, &title, &text, &tags)?,
            Change::Edit {
                id,
                title,
                text,
                tags,
            } => memory::edit(&root, &id, &title, &text, &tags)?,
            Change::Promote { slug, run } => {
                let a = archive::show(&app.project_dir, &slug, &run)?;
                memory::promote(&root, &app.project_dir, &a.summary)?
            }
            Change::Remove { id } => {
                memory::remove(&root, &id)?;
                return Ok(json!({"ok":true}));
            }
        };
        Ok(json!({"ok":true,"note":note}))
    })
    .await
}
