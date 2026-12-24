//! A private, local library. Only an explicit add or promotion writes a personal note.
use crate::archive::Summary;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub project: PathBuf,
    pub slug: String,
    pub run: String,
    pub outcome: String,
    pub archive_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub text: String,
    pub tags: Vec<String>,
    pub updated_at: String,
    pub source: Option<Source>,
}

pub fn home() -> Result<PathBuf> {
    if let Some(path) = std::env::var_os("YUNPAO_MEMORY_DIR") {
        let p = PathBuf::from(path);
        ensure!(p.is_absolute(), "YUNPAO_MEMORY_DIR must be an absolute path");
        return Ok(p);
    }
    Ok(dirs::data_local_dir()
        .context("Could not find the user data directory")?
        .join("yunpao/memory"))
}

pub(crate) fn checked_text(text: &str, max: usize, allow_empty: bool) -> Result<String> {
    let s = text.trim();
    ensure!(allow_empty || !s.is_empty(), "Enter some text");
    ensure!(s.chars().count() <= max, "Text exceeds {max} characters");
    Ok(s.into())
}

pub(crate) fn tags(values: &[String]) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for v in values.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let tag = checked_text(v, 64, false)?;
        if !out.iter().any(|t| t.to_lowercase() == tag.to_lowercase()) {
            out.push(tag);
        }
    }
    ensure!(out.len() <= 24, "At most 24 tags are allowed");
    Ok(out)
}

pub(crate) fn matches_query(query: &str, fields: &[&str]) -> bool {
    let text = fields.join("\n").to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

fn path(root: &Path, id: &str) -> Result<PathBuf> {
    let id = uuid::Uuid::parse_str(id).context("Invalid personal note ID")?;
    Ok(root.join(format!("{id}.json")))
}

fn load(file: &Path) -> Result<Note> {
    ensure!(fs::symlink_metadata(file)?.is_file(), "Expected a regular note file");
    let note: Note = serde_json::from_reader(fs::File::open(file)?)?;
    ensure!(
        file.file_stem().and_then(|s| s.to_str()) == Some(note.id.as_str()),
        "The note ID does not match its file name"
    );
    Ok(note)
}

pub fn show(root: &Path, id: &str) -> Result<Note> {
    load(&path(root, id)?).context("Could not read the personal note")
}

pub fn list(root: &Path, query: &str) -> Result<Vec<Note>> {
    let entries = match fs::read_dir(root) {
        Ok(d) => d,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut out = vec![];
    for ent in entries {
        let e = ent?;
        let p = e.path();
        if !e.file_type()?.is_file() || p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        // A concurrent deletion may happen between the directory scan and this read.
        let n = match load(&p) {
            Ok(n) => n,
            Err(_) if !p.try_exists()? => continue,
            Err(e) => return Err(e),
        };
        let source = n
            .source
            .as_ref()
            .map(|s| format!("{} {} {}", s.slug, s.run, s.outcome))
            .unwrap_or_default();
        if matches_query(query, &[&n.title, &n.text, &n.tags.join(" "), &source]) {
            out.push(n);
        }
    }
    out.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(out)
}

// Protect read-modify-write operations across dashboard and CLI processes. Readers see
// either the old or new note because the whole entry is published by one rename.
fn lock(root: &Path) -> Result<fs::File> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(root)?;
    ensure!(fs::symlink_metadata(root)?.is_dir(), "The personal notes library must be a regular directory");
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join(".write-lock"))?;
    file.lock()?;
    Ok(file)
}

fn write(root: &Path, note: &Note) -> Result<()> {
    let file = tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer_pretty(file.as_file(), note)?;
    file.as_file().sync_all()?;
    file.persist(path(root, &note.id)?)?;
    Ok(())
}

fn fields(
    id: String,
    title: &str,
    text: &str,
    labels: &[String],
    source: Option<Source>,
) -> Result<Note> {
    Ok(Note {
        id,
        title: checked_text(title, 240, false)?,
        text: checked_text(text, 8000, false)?,
        tags: tags(labels)?,
        updated_at: chrono::Utc::now().to_rfc3339(),
        source,
    })
}

pub fn add(root: &Path, title: &str, text: &str, labels: &[String]) -> Result<Note> {
    let note = fields(uuid::Uuid::new_v4().to_string(), title, text, labels, None)?;
    let _lock = lock(root)?;
    write(root, &note)?;
    Ok(note)
}

// A promoted note keeps the archive's UUID, including when two projects have matching slugs.
pub fn promote(root: &Path, project: &Path, a: &Summary) -> Result<Note> {
    let _lock = lock(root)?;
    let file = path(root, &a.id)?;
    if file.try_exists()? {
        return load(&file);
    }
    let source = Source {
        project: project.canonicalize()?,
        slug: a.slug.clone(),
        run: a.run.clone(),
        outcome: a.outcome.clone(),
        archive_id: a.id.clone(),
    };
    let title = format!("{} · {}", a.topic, a.run);
    let note = fields(
        a.id.clone(),
        &title.chars().take(240).collect::<String>(),
        &a.lesson,
        &a.tags,
        Some(source),
    )?;
    write(root, &note)?;
    Ok(note)
}

pub fn edit(root: &Path, id: &str, title: &str, text: &str, labels: &[String]) -> Result<Note> {
    let _lock = lock(root)?;
    let prior = show(root, id)?;
    let note = fields(prior.id, title, text, labels, prior.source)?;
    write(root, &note)?;
    Ok(note)
}

pub fn remove(root: &Path, id: &str) -> Result<()> {
    let file = path(root, id)?;
    let _lock = lock(root)?;
    fs::remove_file(file).context("Could not delete the personal note")
}
