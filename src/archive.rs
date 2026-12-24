//! Immutable project-local snapshots of research runs.
use crate::{memory, research};
use anyhow::{Context, Result, ensure};
use ring::digest::{Context as Hash, SHA256};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    io::{BufReader, ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

pub const GUIDE: &str = include_str!("../skills/research-archive-experiments/SKILL.md");

pub(crate) fn draft(run_dir: &Path) -> Option<String> {
    let path = run_dir.join("memory.md");
    if !fs::symlink_metadata(&path).ok()?.is_file() {
        return None;
    }
    research::read_text(&path)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().chars().take(8000).collect())
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Summary {
    pub id: String,
    pub slug: String,
    pub topic: String,
    pub run: String,
    pub directory: PathBuf,
    pub archived_at: String,
    pub outcome: String,
    pub lesson: String,
    pub tags: Vec<String>,
    pub file_count: usize,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileDigest {
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Archive {
    #[serde(flatten)]
    pub summary: Summary,
    pub record: Option<research::RunRecord>,
    pub missing: Vec<String>,
    pub files: BTreeMap<String, FileDigest>,
}

/// Absence is normal for older runs; symlinks and other file types are errors.
fn exists_as(path: &Path, directory: bool) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) => {
            ensure!(
                if directory { m.is_dir() } else { m.is_file() },
                "Expected a regular {}: {}",
                if directory { "directory" } else { "file" },
                path.display()
            );
            Ok(true)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn topic_dir(project: &Path, slug: &str) -> Result<PathBuf> {
    let root = research::research_root(project);
    ensure!(exists_as(&root, true)?, "The research directory does not exist yet");
    let dir = research::topic_dir(project, slug)?;
    ensure!(exists_as(&dir, true)?, "Research topic not found: {slug}");
    Ok(dir)
}

fn archive_dir(project: &Path, slug: &str, run: &str) -> Result<PathBuf> {
    ensure!(research::valid_id(run), "Invalid run ID");
    let root = topic_dir(project, slug)?.join("archives");
    exists_as(&root, true)?;
    Ok(root.join(run))
}

fn read_archive(dir: &Path, slug: &str, run: &str) -> Result<Archive> {
    ensure!(exists_as(dir, true)?, "Archive not found: {slug}/{run}");
    let manifest = dir.join("archive.json");
    ensure!(exists_as(&manifest, false)?, "Archive manifest is missing");
    let archive: Archive = serde_json::from_reader(BufReader::new(fs::File::open(manifest)?))?;
    ensure!(
        archive.summary.slug == slug && archive.summary.run == run,
        "Archive source does not match its directory"
    );
    Ok(archive)
}

pub fn show(project: &Path, slug: &str, run: &str) -> Result<Archive> {
    read_archive(&archive_dir(project, slug, run)?, slug, run)
}

pub fn report(project: &Path, slug: &str, run: &str) -> Result<Option<String>> {
    let dir = archive_dir(project, slug, run)?;
    ensure!(exists_as(&dir, true)?, "Archive not found");
    let files = dir.join("files");
    ensure!(exists_as(&files, true)?, "The archive has no files directory");
    let path = files.join("report.md");
    Ok(if exists_as(&path, false)? {
        research::read_text(&path)
    } else {
        None
    })
}

// Hash the same bytes that are copied. Verification uses the same walk without an output.
fn walk(
    root: &Path,
    rel: &Path,
    dest: Option<&Path>,
    files: &mut BTreeMap<String, FileDigest>,
) -> Result<()> {
    for entry in fs::read_dir(root.join(rel))? {
        let entry = entry?;
        let child = rel.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if let Some(d) = dest {
                fs::create_dir(d.join(&child))?;
            }
            walk(root, &child, dest, files)?;
            continue;
        }
        ensure!(
            kind.is_file(),
            "Archives only accept regular files and directories. Check {}",
            child.display()
        );
        let mut reader = fs::File::open(entry.path())?;
        let before = reader.metadata()?;
        let mut writer = dest.map(|d| fs::File::create(d.join(&child))).transpose()?;
        let mut hash = Hash::new(&SHA256);
        let mut bytes = 0;
        let mut buf = [0; 32 * 1024];
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            if let Some(w) = &mut writer {
                w.write_all(&buf[..n])?;
            }
            bytes += n as u64;
        }
        let after = reader.metadata()?;
        ensure!(
            bytes == before.len()
                && bytes == after.len()
                && before.modified()? == after.modified()?,
            "File changed while being read: {}",
            child.display()
        );
        let mut sha256 = String::with_capacity(64);
        for b in hash.finish().as_ref() {
            write!(&mut sha256, "{b:02x}")?;
        }
        files.insert(
            child.to_str().context("File name is not valid UTF-8")?.into(),
            FileDigest { bytes, sha256 },
        );
    }
    Ok(())
}

fn read_record(dir: &Path, run: &str) -> Result<Option<research::Topic>> {
    let path = dir.join("yunpao.json");
    if !exists_as(&path, false)? {
        return Ok(None);
    }
    let topic: research::Topic = serde_json::from_reader(BufReader::new(fs::File::open(path)?))
        .context("Could not read the topic's run history")?;
    if let Some(r) = topic.runs.iter().find(|r| r.id == run) {
        ensure!(
            r.stage == research::Stage::Experiments,
            "The selected run is not an experiment"
        );
        // Read the persisted status: the CLI may be a second process beside the dashboard.
        ensure!(
            r.status != "running",
            "The experiment is still marked as running. Wait for it to finish before archiving"
        );
    }
    Ok(Some(topic))
}

/// Return the original snapshot on a retry, even when the working files have changed.
pub fn save(
    project: &Path,
    slug: &str,
    run: &str,
    lesson: &str,
    tags: &[String],
) -> Result<Archive> {
    let target = archive_dir(project, slug, run)?;
    if exists_as(&target, true)? {
        return read_archive(&target, slug, run);
    }
    let topic_path = topic_dir(project, slug)?;
    let topic = read_record(&topic_path, run)?;
    let record = topic
        .as_ref()
        .and_then(|t| t.runs.iter().find(|r| r.id == run))
        .cloned();
    let experiments = topic_path.join("experiments");
    let source = experiments.join(run);
    let has_source = exists_as(&experiments, true)? && exists_as(&source, true)?;
    let failed_run = record
        .as_ref()
        .is_some_and(|r| matches!(r.status.as_str(), "failed" | "stopped" | "interrupted"));
    ensure!(
        has_source || failed_run,
        "No run directory or failure record found for experiment {run}"
    );
    let parent = target.parent().unwrap();
    fs::create_dir_all(parent)?;
    let staging = tempfile::Builder::new()
        .prefix(".pending+")
        .tempdir_in(parent)?;
    let frozen = staging.path().join("files");
    fs::create_dir(&frozen)?;
    let mut files = BTreeMap::new();
    if has_source {
        walk(&source, Path::new(""), Some(&frozen), &mut files)?;
    }
    ensure!(
        failed_run || !files.is_empty(),
        "The experiment directory is empty. There is no evidence to archive"
    );

    let metrics = research::read_json(&frozen.join("metrics.json"));
    let mut missing = Vec::new();
    for name in ["experiment-plan.json", "idea.snapshot.json", "metrics.json"] {
        if !research::read_json(&frozen.join(name)).is_some_and(|v| v.is_object()) {
            missing.push(name.to_string());
        }
    }
    let report = research::read_text(&frozen.join("report.md")).unwrap_or_default();
    if report.trim().is_empty() {
        missing.push("report.md".into());
    }
    if !files
        .iter()
        .any(|(p, file)| p.starts_with("logs/") && file.bytes > 0)
    {
        missing.push("logs/".into());
    }
    let observed =
        research::experiment_outcome(record.as_ref().map(|r| r.status.as_str()), metrics.as_ref());
    let conflicting_record = record
        .as_ref()
        .is_some_and(|r| !r.missing.is_empty() || r.exit_code.is_some_and(|c| c != 0));
    let outcome = if observed == "complete" && (!missing.is_empty() || conflicting_record) {
        "unverified"
    } else {
        observed
    };
    let lesson = if lesson.trim().is_empty() {
        draft(&frozen).unwrap_or_else(|| report.trim().chars().take(600).collect())
    } else {
        lesson.trim().to_string()
    };
    let summary = Summary {
        id: uuid::Uuid::new_v4().to_string(),
        slug: slug.into(),
        topic: topic.map(|t| t.topic).unwrap_or_else(|| slug.into()),
        run: run.into(),
        directory: Path::new("research").join(slug).join("archives").join(run),
        archived_at: chrono::Utc::now().to_rfc3339(),
        outcome: outcome.into(),
        lesson: memory::checked_text(&lesson, 8000, true)?,
        tags: memory::tags(tags)?,
        file_count: files.len(),
    };
    let archive = Archive {
        summary,
        record,
        missing,
        files,
    };
    serde_json::to_writer_pretty(
        fs::File::create(staging.path().join("archive.json"))?,
        &archive,
    )?;
    // Both directories are on one filesystem. A concurrent winner has a nonempty target.
    match fs::rename(staging.path(), &target) {
        Ok(()) => Ok(archive),
        Err(_) if target.is_dir() => read_archive(&target, slug, run),
        Err(e) => Err(e.into()),
    }
}

pub fn verify(project: &Path, slug: &str, run: &str) -> Result<usize> {
    let dir = archive_dir(project, slug, run)?;
    let a = read_archive(&dir, slug, run)?;
    let frozen = dir.join("files");
    ensure!(exists_as(&frozen, true)?, "Archived evidence directory is missing");
    let mut actual = BTreeMap::new();
    walk(&frozen, Path::new(""), None, &mut actual)?;
    for (path, digest) in &a.files {
        ensure!(
            actual.get(path) == Some(digest),
            "Archived file is missing or its contents have changed: {path}"
        );
    }
    ensure!(
        actual.len() == a.files.len() && a.summary.file_count == actual.len(),
        "The archive manifest does not match the snapshot"
    );
    Ok(actual.len())
}

pub fn list(project: &Path, topic: Option<&str>, query: &str) -> Result<Vec<Summary>> {
    let root = research::research_root(project);
    if !exists_as(&root, true)? {
        return Ok(Vec::new());
    }
    if let Some(t) = topic {
        ensure!(research::valid_id(t), "Invalid topic ID");
    }
    let mut out = vec![];
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let slug = entry.file_name().to_string_lossy().into_owned();
        if !entry.file_type()?.is_dir()
            || !research::valid_id(&slug)
            || topic.is_some_and(|t| t != slug)
        {
            continue;
        }
        let archives = entry.path().join("archives");
        if !exists_as(&archives, true)? {
            continue;
        }
        for run in fs::read_dir(archives)? {
            let run = run?;
            let id = run.file_name().to_string_lossy().into_owned();
            if !research::valid_id(&id) || !run.file_type()?.is_dir() {
                continue;
            }
            let a = read_archive(&run.path(), &slug, &id)?.summary;
            if memory::matches_query(
                query,
                &[
                    &a.topic,
                    &a.slug,
                    &a.run,
                    &a.outcome,
                    &a.lesson,
                    &a.tags.join(" "),
                ],
            ) {
                out.push(a);
            }
        }
    }
    out.sort_by(|a, b| {
        b.archived_at
            .cmp(&a.archived_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(out)
}
