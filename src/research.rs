//! Research workflow: runs the three research skills (collect papers → develop ideas →
//! run experiments) with external agent CLIs, one stage at a time.
//!
//! Each stage can use a different agent (e.g. Gemini for ideas, Codex for experiments).
//! Stages hand off through files in `research/<slug>/`, as the skills define, so any
//! harness works: yunpao only starts the CLI, shows what it does and checks the outputs.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
};

const SKILL_PAPERS: &str = include_str!("../skills/research-collect-papers/SKILL.md");
const SKILL_IDEAS: &str = include_str!("../skills/research-generate-ideas/SKILL.md");
const SKILL_EXPERIMENTS: &str = include_str!("../skills/research-run-experiments/SKILL.md");
const SKILL_YUNPAO: &str = include_str!("../SKILL.md");

// ── Stages ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Papers,
    Ideas,
    Experiments,
}

impl Stage {
    pub const ALL: [Stage; 3] = [Stage::Papers, Stage::Ideas, Stage::Experiments];

    pub fn key(self) -> &'static str {
        match self {
            Stage::Papers => "papers",
            Stage::Ideas => "ideas",
            Stage::Experiments => "experiments",
        }
    }

    pub fn parse(s: &str) -> Option<Stage> {
        Stage::ALL.into_iter().find(|st| st.key() == s)
    }

    fn label(self) -> &'static str {
        match self {
            Stage::Papers => "收集论文",
            Stage::Ideas => "思考 idea",
            Stage::Experiments => "进行实验",
        }
    }

    fn skill(self) -> &'static str {
        match self {
            Stage::Papers => SKILL_PAPERS,
            Stage::Ideas => SKILL_IDEAS,
            Stage::Experiments => SKILL_EXPERIMENTS,
        }
    }
}

// ── Agent configuration ──────────────────────────────────────────────────────

/// How an agent CLI reports what it does on stdout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// `codex exec --json`
    Codex,
    /// `claude -p --output-format stream-json --verbose`
    Claude,
    /// `gemini --output-format stream-json`
    Gemini,
    /// `pi --mode json`
    Pi,
    /// Anything else: each stdout line is shown as agent text.
    Text,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSpec {
    /// argv. `{prompt}` is replaced by the stage prompt; without it the prompt goes to stdin.
    /// `{yunpao_cache}` / `{yunpao_config}` expand to yunpao's local state directories.
    pub command: Vec<String>,
    pub format: Format,
}

/// `agents.toml` next to config.toml: which agent runs each stage, plus user-defined agents.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentsConfig {
    #[serde(default)]
    pub stages: BTreeMap<String, String>,
    #[serde(default)]
    pub agents: BTreeMap<String, AgentSpec>,
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// Presets for the agent CLIs we know. A user agent with the same name replaces the preset.
pub fn builtin_agents() -> BTreeMap<String, AgentSpec> {
    BTreeMap::from([
        (
            "codex".into(),
            AgentSpec {
                // workspace-write keeps writes inside the project; network is needed for
                // literature search and for yunpao's ssh, and yunpao's own state lives outside.
                command: s(&[
                    "codex",
                    "--search",
                    "exec",
                    "--json",
                    "--skip-git-repo-check",
                    "-s",
                    "workspace-write",
                    "-c",
                    "sandbox_workspace_write.network_access=true",
                    "--add-dir",
                    "{yunpao_cache}",
                    "--add-dir",
                    "{yunpao_config}",
                    "-",
                ]),
                format: Format::Codex,
            },
        ),
        (
            "claude".into(),
            AgentSpec {
                command: s(&[
                    "claude",
                    "-p",
                    "--output-format",
                    "stream-json",
                    "--verbose",
                    "--permission-mode",
                    "acceptEdits",
                    "--allowedTools",
                    "Bash,Read,Write,Edit,Glob,Grep,WebSearch,WebFetch,TodoWrite",
                ]),
                format: Format::Claude,
            },
        ),
        (
            "gemini".into(),
            AgentSpec {
                command: s(&[
                    "gemini",
                    "--output-format",
                    "stream-json",
                    "--approval-mode",
                    "yolo",
                    "-p",
                    "{prompt}",
                ]),
                format: Format::Gemini,
            },
        ),
        (
            "pi".into(),
            AgentSpec {
                command: s(&["pi", "--mode", "json", "{prompt}"]),
                format: Format::Pi,
            },
        ),
    ])
}

impl AgentsConfig {
    pub fn path() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .context("Invalid path")?
            .join("yunpao")
            .join("agents.toml"))
    }

    pub fn load() -> Self {
        Self::path()
            .ok()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let body = format!(
            "# Which agent CLI runs each research stage, and your own agents.\n\
             # Add an agent like this (format: codex | claude | gemini | pi | text):\n\
             # [agents.my-codex]\n\
             # command = [\"codex\", \"exec\", \"--json\", \"-m\", \"o3\", \"-\"]\n\
             # format = \"codex\"\n\
             # \"{{prompt}}\" in command is replaced by the stage prompt; otherwise it is sent on stdin.\n\n{}",
            toml::to_string_pretty(self)?
        );
        std::fs::write(&path, body)?;
        Ok(())
    }

    /// Presets merged with the user's own agents.
    pub fn all_agents(&self) -> BTreeMap<String, AgentSpec> {
        let mut all = builtin_agents();
        all.extend(self.agents.clone());
        all
    }

    /// The agent configured for a stage; otherwise the first installed preset.
    pub fn agent_for(&self, stage: Stage) -> String {
        if let Some(a) = self
            .stages
            .get(stage.key())
            .filter(|a| self.all_agents().contains_key(*a))
        {
            return a.clone();
        }
        ["codex", "claude", "gemini", "pi"]
            .into_iter()
            .find(|a| find_in_path(a).is_some())
            .unwrap_or("codex")
            .to_string()
    }
}

pub fn find_in_path(cmd: &str) -> Option<PathBuf> {
    if cmd.contains('/') {
        let p = PathBuf::from(shellexpand::tilde(cmd).as_ref());
        return p.is_file().then_some(p);
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(cmd))
        .find(|p| p.is_file())
}

fn yunpao_dir(base: Option<PathBuf>) -> String {
    let dir = base.unwrap_or_else(std::env::temp_dir).join("yunpao");
    let _ = std::fs::create_dir_all(&dir);
    dir.to_string_lossy().into_owned()
}

// ── Topic state ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    pub candidate: String,
    #[serde(default)]
    pub note: String,
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    pub id: String,
    pub stage: Stage,
    pub agent: String,
    #[serde(default)]
    pub feedback: String,
    #[serde(default)]
    pub refine: bool,
    pub started_at: String,
    #[serde(default)]
    pub ended_at: Option<String>,
    /// running | done | failed | stopped | interrupted
    pub status: String,
    #[serde(default)]
    pub exit_code: Option<i32>,
    /// Expected outputs that were missing or unreadable when the agent exited.
    #[serde(default)]
    pub missing: Vec<String>,
    #[serde(default)]
    pub usage: Option<Value>,
}

/// `research/<slug>/yunpao.json`
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    pub topic: String,
    #[serde(default)]
    pub constraints: String,
    pub created_at: String,
    #[serde(default)]
    pub selected: Option<Selection>,
    #[serde(default)]
    pub runs: Vec<RunRecord>,
}

static STATE_LOCK: Mutex<()> = Mutex::new(());

/// The stage running for a topic (keyed by its directory).
struct Running {
    run_id: String,
    /// Process group id; 0 until the agent has started.
    pid: u32,
    stopped: bool,
}

static RUNNING: LazyLock<Mutex<HashMap<PathBuf, Running>>> = LazyLock::new(Default::default);

pub fn research_root(project: &Path) -> PathBuf {
    project.join("research")
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && !matches!(id, "." | "..")
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Resolve one topic, including existing symlinks, without leaving the research root.
pub fn topic_dir(project: &Path, slug: &str) -> Result<PathBuf> {
    ensure!(valid_id(slug), "Invalid research directory");
    let root = research_root(project);
    let dir = root.join(slug);
    if dir.exists() {
        let real = dir.canonicalize()?;
        ensure!(
            real.parent() == Some(root.canonicalize()?.as_path()),
            "The research directory is outside the project"
        );
    }
    Ok(dir)
}

fn topic_file(dir: &Path) -> PathBuf {
    dir.join("yunpao.json")
}

pub fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn load_topic(dir: &Path) -> Result<Topic> {
    let _g = STATE_LOCK.lock().unwrap();
    let raw = std::fs::read_to_string(topic_file(dir)).context("research topic not found")?;
    let mut t: Topic = serde_json::from_str(&raw).context("yunpao.json is not valid")?;
    // A run still marked running that this process isn't running was cut off by a restart.
    let running = running_run(dir);
    for r in t.runs.iter_mut().filter(|r| r.status == "running") {
        if running.as_deref() != Some(&r.id) {
            r.status = "interrupted".into();
        }
    }
    Ok(t)
}

fn update_topic(dir: &Path, f: impl FnOnce(&mut Topic)) -> Result<Topic> {
    let _g = STATE_LOCK.lock().unwrap();
    let raw = std::fs::read_to_string(topic_file(dir))?;
    let mut t: Topic = serde_json::from_str(&raw)?;
    f(&mut t);
    std::fs::write(topic_file(dir), serde_json::to_string_pretty(&t)?)?;
    Ok(t)
}

fn slugify(topic: &str) -> String {
    let mut out = String::new();
    for c in topic.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 40 {
            break;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        format!("research-{}", chrono::Local::now().format("%m%d"))
    } else {
        out
    }
}

pub fn create_topic(project: &Path, topic: &str, constraints: &str) -> Result<String> {
    let topic = topic.trim();
    ensure!(!topic.is_empty(), "Enter a research topic");
    let root = research_root(project);
    std::fs::create_dir_all(&root)?;
    let base = slugify(topic);
    let mut slug = base.clone();
    let mut n = 2;
    while root.join(&slug).exists() {
        slug = format!("{base}-{n}");
        n += 1;
    }
    let dir = root.join(&slug);
    std::fs::create_dir_all(dir.join(".yunpao"))?;
    let t = Topic {
        topic: topic.to_string(),
        constraints: constraints.trim().to_string(),
        created_at: now(),
        selected: None,
        runs: vec![],
    };
    std::fs::write(topic_file(&dir), serde_json::to_string_pretty(&t)?)?;
    Ok(slug)
}

pub fn list_topics(project: &Path) -> Vec<Value> {
    let mut out: Vec<(String, Value)> = std::fs::read_dir(research_root(project))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let slug = e.file_name().into_string().ok()?;
            let dir = topic_dir(project, &slug).ok()?;
            let t = load_topic(&dir).ok()?;
            let last = t.runs.last();
            let outcome = last
                .filter(|r| r.stage == Stage::Experiments && r.status == "done")
                .and_then(|r| {
                    read_json(
                        &e.path()
                            .join("experiments")
                            .join(&r.id)
                            .join("metrics.json"),
                    )
                })
                .and_then(|m| m["status"].as_str().map(String::from));
            Some((
                t.created_at.clone(),
                json!({
                    "slug": slug,
                    "topic": t.topic,
                    "created_at": t.created_at,
                    "last_stage": last.map(|r| r.stage),
                    "last_status": last.map(|r| r.status.clone()),
                    "last_outcome": outcome,
                }),
            ))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, v)| v).collect()
}

pub fn select_candidate(dir: &Path, candidate: &str, note: &str) -> Result<Topic> {
    ensure!(!candidate.trim().is_empty(), "No research idea selected");
    let _g = STATE_LOCK.lock().unwrap();
    let running = RUNNING.lock().unwrap();
    ensure!(
        !running.contains_key(dir),
        "Wait for the current stage to finish before selecting an idea"
    );
    let mut topic: Topic = serde_json::from_str(&std::fs::read_to_string(topic_file(dir))?)?;
    require_stage_ready(&topic, Stage::Ideas)?;
    let candidates =
        read_json(&dir.join("ideas/candidates.json")).context("No valid idea candidates found")?;
    ensure!(
        candidates["candidates"].as_array().is_some_and(|items| {
            items
                .iter()
                .any(|c| c["id"].as_str() == Some(candidate.trim()))
        }),
        "Idea candidate not found: {}",
        candidate.trim()
    );
    topic.selected = Some(Selection {
        candidate: candidate.trim().into(),
        note: note.trim().into(),
        at: now(),
    });
    std::fs::write(topic_file(dir), serde_json::to_string_pretty(&topic)?)?;
    Ok(topic)
}

// ── Artifacts ────────────────────────────────────────────────────────────────

const MAX_FILE: u64 = 2 * 1024 * 1024;

pub(crate) fn read_text(p: &Path) -> Option<String> {
    let meta = std::fs::metadata(p).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    std::fs::read_to_string(p).ok()
}

pub(crate) fn read_json(p: &Path) -> Option<Value> {
    // Agents sometimes wrap JSON files in ``` fences.
    let t = read_text(p)?;
    let t = t.trim();
    let t = t
        .strip_prefix("```json")
        .or_else(|| t.strip_prefix("```"))
        .unwrap_or(t);
    serde_json::from_str(t.strip_suffix("```").unwrap_or(t).trim()).ok()
}

/// Everything the stages have written so far, for the dashboard.
pub fn artifacts(dir: &Path) -> Value {
    let topic = load_topic(dir).ok();
    let idea = read_json(&dir.join("ideas/idea.json"));
    let mut experiments: Vec<((bool, usize, std::time::SystemTime), Value)> =
        std::fs::read_dir(dir.join("experiments"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| {
                let p = e.path();
                let id = e.file_name().into_string().ok()?;
                let mtime = e.metadata().and_then(|m| m.modified()).ok()?;
                let mut files: Vec<String> = std::fs::read_dir(&p)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter_map(|f| f.file_name().into_string().ok())
                    .collect();
                files.sort();
                let record = topic
                    .as_ref()
                    .and_then(|t| t.runs.iter().enumerate().find(|(_, r)| r.id == id));
                let metrics = read_json(&p.join("metrics.json"));
                let snapshot = read_json(&p.join("idea.snapshot.json"));
                let matches_idea = snapshot.as_ref().zip(idea.as_ref()).map(|(a, b)| a == b);
                let run_status = record.map(|(_, r)| r.status.as_str());
                let outcome = experiment_outcome(run_status, metrics.as_ref());
                Some((
                    (record.is_some(), record.map(|(i, _)| i).unwrap_or(0), mtime),
                    json!({
                        "id": id,
                        "status": outcome,
                        "run_status": run_status,
                        "matches_idea": matches_idea,
                        "memory": crate::archive::draft(&p),
                        "report": read_text(&p.join("report.md")),
                        "metrics": metrics,
                        "plan": read_json(&p.join("experiment-plan.json")),
                        "files": files,
                    }),
                ))
            })
            .collect();
    experiments.sort_by_key(|e| std::cmp::Reverse(e.0));
    json!({
        "papers": read_json(&dir.join("papers/papers.json")),
        "survey": read_text(&dir.join("papers/survey.md")),
        "candidates": read_json(&dir.join("ideas/candidates.json")),
        "idea": idea,
        "ideas_md": read_text(&dir.join("ideas/ideas.md")),
        "experiments": experiments.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
    })
}

pub(crate) fn experiment_outcome(
    run_status: Option<&str>,
    metrics: Option<&Value>,
) -> &'static str {
    match run_status {
        Some("running") => "running",
        Some("failed") => "failed",
        Some("stopped") => "stopped",
        Some("interrupted") => "interrupted",
        Some("done") => match metrics.and_then(|m| m["status"].as_str()) {
            Some("complete") => "complete",
            Some("incomplete") => "incomplete",
            _ => "unverified",
        },
        _ => "unverified",
    }
}

fn require_stage_ready(topic: &Topic, stage: Stage) -> Result<()> {
    if let Some(last) = topic.runs.iter().rev().find(|r| r.stage == stage) {
        ensure!(
            last.status == "done",
            "The most recent {} run is incomplete. Finish or retry that stage first",
            stage.key()
        );
    }
    if stage == Stage::Ideas {
        let papers = topic.runs.iter().rposition(|r| r.stage == Stage::Papers);
        let ideas = topic.runs.iter().rposition(|r| r.stage == Stage::Ideas);
        ensure!(
            !papers.is_some_and(|p| ideas.is_none_or(|i| p > i)),
            "A newer literature review is available. Generate ideas from it before continuing"
        );
    }
    Ok(())
}

/// Outputs the stage must leave behind; returns the ones missing or not parseable.
fn check_outputs(
    stage: Stage,
    dir: &Path,
    run_id: &str,
    started: std::time::SystemTime,
) -> Vec<String> {
    let mut missing = vec![];
    let fresh_text = |rel: &str| {
        let path = dir.join(rel);
        std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t >= started)
            && read_text(&path).is_some_and(|s| !s.trim().is_empty())
    };
    let required = match stage {
        Stage::Papers => vec![
            "papers/papers.json".to_string(),
            "papers/survey.md".to_string(),
        ],
        Stage::Ideas => vec![
            "ideas/idea.json".to_string(),
            "ideas/candidates.json".to_string(),
            "ideas/ideas.md".to_string(),
        ],
        Stage::Experiments => {
            let base = format!("experiments/{run_id}");
            if !dir.join(&base).join("logs").is_dir()
                || std::fs::read_dir(dir.join(&base).join("logs"))
                    .map(|mut entries| !entries.any(|e| e.is_ok_and(|e| e.path().is_file())))
                    .unwrap_or(true)
            {
                missing.push(format!("{base}/logs/ (actual run logs required)"));
            }
            vec![
                format!("{base}/report.md"),
                format!("{base}/metrics.json"),
                format!("{base}/experiment-plan.json"),
                format!("{base}/idea.snapshot.json"),
            ]
        }
    };
    for rel in required {
        if !fresh_text(&rel) {
            missing.push(format!("{rel} (missing or empty for this run)"));
        } else if rel.ends_with(".json")
            && !read_json(&dir.join(&rel)).is_some_and(|v| v.is_object())
        {
            missing.push(format!("{rel} (valid JSON object required)"));
        }
    }
    if missing.is_empty() && stage == Stage::Ideas {
        let idea = read_json(&dir.join("ideas/idea.json")).unwrap();
        let candidates = read_json(&dir.join("ideas/candidates.json")).unwrap();
        let id = idea["candidate_id"].as_str();
        if id.is_none()
            || !candidates["candidates"]
                .as_array()
                .is_some_and(|cs| cs.iter().any(|c| c["id"].as_str() == id))
        {
            missing.push("candidate_id in ideas/idea.json must match a valid candidate".into());
        }
        if let Ok(topic) = load_topic(dir)
            && topic
                .selected
                .as_ref()
                .is_some_and(|s| Some(s.candidate.as_str()) != id)
        {
            missing.push("ideas/idea.json does not match the selected candidate".into());
        }
    }
    if missing.is_empty()
        && stage == Stage::Papers
        && !read_json(&dir.join("papers/papers.json")).unwrap()["papers"].is_array()
    {
        missing.push("papers/papers.json is missing its papers array".into());
    }
    missing
}

// ── Prompts ──────────────────────────────────────────────────────────────────

fn candidate_title(dir: &Path, id: &str) -> String {
    read_json(&dir.join("ideas/candidates.json"))
        .and_then(|v| {
            v["candidates"]
                .as_array()?
                .iter()
                .find(|c| c["id"].as_str() == Some(id))
                .map(|c| c["title"].as_str().unwrap_or("").to_string())
        })
        .unwrap_or_default()
}

/// Build stage instructions and prescribe the current language for user-facing outputs.
pub fn build_prompt(
    stage: Stage,
    dir_rel: &str,
    dir: &Path,
    topic: &Topic,
    feedback: &str,
    run_id: &str,
    refine: bool,
) -> String {
    let constraints = if topic.constraints.is_empty() {
        "未说明"
    } else {
        &topic.constraints
    };
    let language_instruction = crate::config::Global::read_language().agent_instruction();
    let mut p = format!(
        "{language_instruction}\n\n你在 yunpao 编排的科研流程中执行「{label}」这一阶段。你在非交互模式下运行：用户看不到你的提问，也无法回答。\
         信息不足时按工作流要求在输出文件中写明并标为 incomplete，不要停下来等待回答。\n\n\
         研究主题：{topic}\n\
         约束（算力、时间、数据等）：{constraints}\n\
         研究目录：{dir_rel}/（相对当前工作目录）。本阶段的输出都写在这个目录里；不要改动与本阶段无关的文件，\
         也不要删除或覆盖 {dir_rel}/yunpao.json 和 {dir_rel}/.yunpao/。\n",
        label = stage.label(),
        topic = topic.topic,
    );

    match stage {
        Stage::Papers => {
            if dir.join("papers/papers.json").is_file() {
                p.push_str("已有上一轮的 papers/papers.json 和 survey.md：在其基础上补充和修订，保留已有论文 ID。\n");
            }
        }
        Stage::Ideas => {
            p.push_str(&format!(
                "文献依据：{dir_rel}/papers/papers.json 和 {dir_rel}/papers/survey.md。\n"
            ));
            let reports: Vec<String> = std::fs::read_dir(dir.join("experiments"))
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| e.path().join("report.md").is_file())
                .filter_map(|e| e.file_name().into_string().ok())
                .map(|id| format!("{dir_rel}/experiments/{id}/report.md"))
                .collect();
            if !reports.is_empty() {
                p.push_str(&format!(
                    "已有实验反馈，修订 idea 时要参考：{}\n",
                    reports.join("、")
                ));
            }
        }
        Stage::Experiments => {
            p.push_str(&format!(
                "选定的研究方案：{dir_rel}/ideas/idea.json（候选比较见 {dir_rel}/ideas/ideas.md）。\n\
                 本次实验的 run-id 用 {run_id}，输出写在 {dir_rel}/experiments/{run_id}/。实验代码放在 {dir_rel}/code/，除非项目里已有可用代码。\n保存当前 ideas/idea.json 的原样快照到实验目录的 idea.snapshot.json；metrics.json 的 status 必须是 complete 或 incomplete，依据实际完成程度填写。\n"
            ));
        }
    }

    if matches!(stage, Stage::Ideas | Stage::Experiments) && dir.join("archives").is_dir() {
        p.push_str(&format!("\n本课题的历史实验记忆在 {dir_rel}/archives/<run-id>/archive.json。可按需查阅相关经验、运行状态和证据路径，再与当前方案核对。\n"));
    }

    if refine && let Some(sel) = &topic.selected {
        let title = candidate_title(dir, &sel.candidate);
        p.push_str(&format!(
            "\n本次任务是修订，不是重新构思：用户在 ideas/candidates.json 中选择了候选 {} {title}。\
             把 ideas/idea.json 改写为这个候选的完整方案（字段 candidate_id 设为 {}）；旧的 idea.json 另存为 ideas/idea.v<N>.json，\
             并在 ideas.md 末尾记录修改原因。candidates.json 中把这个候选的 selected 设为 true，其他候选的 selected 设为 false，保留其余字段。\n",
            sel.candidate, sel.candidate
        ));
        if !sel.note.is_empty() {
            p.push_str(&format!("用户对这个 idea 的意见：{}\n", sel.note));
        }
    }
    if !feedback.trim().is_empty() {
        p.push_str(&format!(
            "\n用户对本阶段的要求和意见（优先满足）：\n{}\n",
            feedback.trim()
        ));
    }

    // Fixed key names so the dashboard can show any agent's output.
    match stage {
        Stage::Papers => p.push_str(
            "\n输出格式补充：papers.json 是 UTF-8 JSON 对象。papers 数组每项至少包含 id、title、authors（数组）、year、venue、url、\
             read_scope（\"fulltext\" / \"abstract\" / \"unread\"）、method、findings、limitations、evidence；\
             gaps 数组每项包含 id、description、basis（\"stated\" = 原文明确指出，\"inferred\" = 基于对比的推测）、paper_ids（数组）。\n",
        ),
        Stage::Ideas => p.push_str(
            "\n输出格式补充：除 ideas.md 和 idea.json 外，再写 ideas/candidates.json：\
             {\"candidates\": [{\"id\": \"c1\", \"title\": \"\", \"summary\": \"\", \"hypothesis\": \"\", \"closest_work\": [\"论文 id\"], \
             \"difference\": \"\", \"cost\": \"\", \"risks\": \"\", \"recommended\": false, \"selected\": false}]}，\
             恰好一个候选 recommended 为 true。idea.json 增加字段 candidate_id，写明它对应哪个候选。\n",
        ),
        Stage::Experiments => {
            p.push_str("\n需要在远程服务器上跑实验时使用 yunpao CLI（说明见下）。运行前先看项目根目录的 yunpao.toml 和 `yunpao session list`。");
            p.push_str("长任务用 `yunpao run <action>` 或 `yunpao exec` 放到后台，再用 `yunpao logs` 轮询，不要用 --watch 一直挂着。\n");
            p.push_str(&format!("\n<yunpao-cli>\n{SKILL_YUNPAO}\n</yunpao-cli>\n"));
            p.push_str(&format!("\n<archive-skill>\n{}\n</archive-skill>\n本轮采用归档技能的「运行中」模式，仅在实验目录写 memory.md 草稿。运行结束后的保存与个人库操作由用户选择。\n", crate::archive::GUIDE));
        }
    }

    p.push_str(&format!(
        "\n下面是这一阶段的工作流说明，按它执行：\n<workflow>\n{}\n</workflow>\n\n\
         完成后简要说明做了什么、输出文件在哪，以及哪些地方证据不足或未完成。\n\n{language_instruction}\n",
        stage.skill()
    ));
    p
}

// ── Agent output → events ────────────────────────────────────────────────────

/// One thing the agent did, normalized across CLIs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentEvent {
    pub ts: String,
    /// message | thinking | tool | tool_result | status | error | usage
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

fn event(kind: &str, title: &str, text: impl Into<String>) -> AgentEvent {
    AgentEvent {
        ts: chrono::Local::now().format("%H:%M:%S").to_string(),
        kind: kind.into(),
        title: title.into(),
        text: text.into(),
        ok: None,
        data: None,
    }
}

fn result_event(title: &str, text: impl Into<String>, ok: bool) -> AgentEvent {
    AgentEvent {
        ok: Some(ok),
        ..event("tool_result", title, clip(&text.into(), 3000))
    }
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let head: String = s.chars().take(max).collect();
    format!("{head}\n… (truncated)")
}

/// The interesting part of a tool's arguments: the command, path, query or URL.
fn summarize_args(v: &Value) -> String {
    for k in [
        "command",
        "cmd",
        "file_path",
        "path",
        "absolute_path",
        "query",
        "url",
        "pattern",
        "description",
        "prompt",
    ] {
        match &v[k] {
            Value::String(s) if !s.is_empty() => return clip(s, 400),
            Value::Array(a) if !a.is_empty() => {
                return clip(
                    &a.iter()
                        .map(|x| x.as_str().map(String::from).unwrap_or(x.to_string()))
                        .collect::<Vec<_>>()
                        .join(" "),
                    400,
                );
            }
            _ => {}
        }
    }
    if v.is_null() {
        String::new()
    } else {
        clip(&v.to_string(), 400)
    }
}

/// Text from a string or from an array of {type: text, text} blocks.
fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter_map(|b| b["text"].as_str().or(b.as_str()))
            .collect::<Vec<_>>()
            .join("\n"),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

pub struct Parser {
    format: Format,
    /// Gemini streams assistant text in deltas; collected here until something else happens.
    pending: String,
}

impl Parser {
    pub fn new(format: Format) -> Self {
        Parser {
            format,
            pending: String::new(),
        }
    }

    pub fn line(&mut self, line: &str) -> Vec<AgentEvent> {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            return vec![];
        }
        if self.format == Format::Text {
            return vec![event("message", "", line)];
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            // Banners and warnings some CLIs print between JSON lines.
            return vec![event("status", "", clip(line, 500))];
        };
        match self.format {
            Format::Codex => codex_event(&v),
            Format::Claude => claude_event(&v),
            Format::Gemini => self.gemini_event(&v),
            Format::Pi => pi_event(&v),
            Format::Text => unreachable!(),
        }
    }

    pub fn finish(&mut self) -> Vec<AgentEvent> {
        self.flush()
    }

    fn flush(&mut self) -> Vec<AgentEvent> {
        if self.pending.trim().is_empty() {
            self.pending.clear();
            return vec![];
        }
        vec![event("message", "", std::mem::take(&mut self.pending))]
    }

    fn gemini_event(&mut self, v: &Value) -> Vec<AgentEvent> {
        let ty = v["type"].as_str().unwrap_or("");
        if ty == "message" {
            if v["role"].as_str() != Some("assistant") {
                return vec![];
            }
            self.pending.push_str(v["content"].as_str().unwrap_or(""));
            if v["delta"].as_bool() == Some(true) {
                return vec![];
            }
            return self.flush();
        }
        let mut out = self.flush();
        match ty {
            "init" => out.push(event(
                "status",
                "会话开始",
                v["model"].as_str().unwrap_or(""),
            )),
            "tool_use" => out.push(event(
                "tool",
                v["tool_name"].as_str().unwrap_or("tool"),
                summarize_args(&v["parameters"]),
            )),
            "tool_result" => {
                let ok = v["status"].as_str() != Some("error");
                let text = if ok {
                    text_of(&v["output"])
                } else {
                    v["error"]["message"].as_str().unwrap_or("").to_string()
                };
                out.push(result_event("", text, ok));
            }
            "error" => out.push(event(
                "error",
                v["severity"].as_str().unwrap_or(""),
                v["message"].as_str().unwrap_or(""),
            )),
            "result" => {
                if v["status"].as_str() == Some("error") {
                    out.push(event(
                        "error",
                        "",
                        v["error"]["message"].as_str().unwrap_or("Run failed"),
                    ));
                }
                if !v["stats"].is_null() {
                    out.push(AgentEvent {
                        data: Some(v["stats"].clone()),
                        ..event("usage", "", "")
                    });
                }
            }
            _ => {}
        }
        out
    }
}

fn codex_event(v: &Value) -> Vec<AgentEvent> {
    let item = &v["item"];
    let it = item["type"].as_str().unwrap_or("");
    match (v["type"].as_str().unwrap_or(""), it) {
        ("thread.started", _) => vec![event(
            "status",
            "会话开始",
            v["thread_id"].as_str().unwrap_or(""),
        )],
        ("item.started", "command_execution") => {
            let raw = item["command"].as_str().unwrap_or("");
            // codex wraps commands as `/bin/zsh -lc '<cmd>'`; show the inner command.
            let cmd = shlex::split(raw)
                .filter(|p| p.len() == 3 && matches!(p[1].as_str(), "-lc" | "-c"))
                .map(|mut p| p.remove(2))
                .unwrap_or_else(|| raw.to_string());
            vec![event("tool", "命令", clip(&cmd, 600))]
        }
        ("item.completed", "command_execution") => {
            let code = item["exit_code"].as_i64();
            let mut text = item["aggregated_output"].as_str().unwrap_or("").to_string();
            if let Some(c) = code.filter(|c| *c != 0) {
                text = format!("exit {c}\n{text}");
            }
            vec![result_event("", text, code.unwrap_or(0) == 0)]
        }
        ("item.completed", "agent_message") => {
            vec![event("message", "", item["text"].as_str().unwrap_or(""))]
        }
        ("item.completed", "reasoning") => {
            vec![event("thinking", "", item["text"].as_str().unwrap_or(""))]
        }
        ("item.completed", "file_change") => {
            let paths: Vec<String> = item["changes"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|c| {
                    format!(
                        "{} {}",
                        c["kind"].as_str().unwrap_or(""),
                        c["path"].as_str().unwrap_or("")
                    )
                })
                .collect();
            vec![event("tool", "改文件", paths.join("\n"))]
        }
        ("item.completed", "web_search") => vec![event(
            "tool",
            "网页检索",
            item["query"].as_str().unwrap_or(""),
        )],
        ("item.completed", "mcp_tool_call") => vec![event(
            "tool",
            &format!(
                "{}.{}",
                item["server"].as_str().unwrap_or(""),
                item["tool"].as_str().unwrap_or("")
            ),
            summarize_args(&item["arguments"]),
        )],
        ("item.completed", "todo_list") | ("item.updated", "todo_list") => {
            let items: Vec<String> = item["items"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|t| {
                    format!(
                        "{} {}",
                        if t["completed"].as_bool() == Some(true) {
                            "☑"
                        } else {
                            "☐"
                        },
                        t["text"].as_str().unwrap_or("")
                    )
                })
                .collect();
            vec![event("status", "计划", items.join("\n"))]
        }
        ("item.completed", "error") => {
            vec![event("error", "", item["message"].as_str().unwrap_or(""))]
        }
        ("turn.completed", _) => vec![AgentEvent {
            data: Some(v["usage"].clone()),
            ..event("usage", "", "")
        }],
        ("turn.failed", _) => vec![event(
            "error",
            "",
            v["error"]["message"].as_str().unwrap_or("Run failed"),
        )],
        ("error", _) => vec![event("error", "", v["message"].as_str().unwrap_or(""))],
        _ => vec![],
    }
}

fn claude_event(v: &Value) -> Vec<AgentEvent> {
    let blocks = || {
        v["message"]["content"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    };
    match v["type"].as_str().unwrap_or("") {
        "system" if v["subtype"].as_str() == Some("init") => {
            vec![event(
                "status",
                "会话开始",
                v["model"].as_str().unwrap_or(""),
            )]
        }
        "assistant" => blocks()
            .iter()
            .filter_map(|b| match b["type"].as_str()? {
                "text" => Some(event("message", "", b["text"].as_str().unwrap_or(""))),
                "thinking" => Some(event("thinking", "", b["thinking"].as_str().unwrap_or(""))),
                "tool_use" => Some(event(
                    "tool",
                    b["name"].as_str().unwrap_or("tool"),
                    summarize_args(&b["input"]),
                )),
                _ => None,
            })
            .collect(),
        "user" => blocks()
            .iter()
            .filter(|b| b["type"].as_str() == Some("tool_result"))
            .map(|b| {
                result_event(
                    "",
                    text_of(&b["content"]),
                    b["is_error"].as_bool() != Some(true),
                )
            })
            .collect(),
        "result" => {
            let mut out = vec![];
            if v["is_error"].as_bool() == Some(true) {
                out.push(event(
                    "error",
                    "",
                    v["result"].as_str().unwrap_or("Run failed"),
                ));
            }
            let mut usage = v["usage"].clone();
            if let Some(cost) = v["total_cost_usd"].as_f64() {
                usage["total_cost_usd"] = json!(cost);
            }
            out.push(AgentEvent {
                data: Some(usage),
                ..event("usage", "", "")
            });
            out
        }
        _ => vec![],
    }
}

fn pi_event(v: &Value) -> Vec<AgentEvent> {
    match v["type"].as_str().unwrap_or("") {
        "session" => vec![event("status", "会话开始", v["id"].as_str().unwrap_or(""))],
        "message_end" if v["message"]["role"].as_str() == Some("assistant") => {
            let m = &v["message"];
            let mut out: Vec<AgentEvent> = m["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|b| match b["type"].as_str()? {
                    "text" => Some(event("message", "", b["text"].as_str().unwrap_or(""))),
                    "thinking" => Some(event("thinking", "", b["thinking"].as_str().unwrap_or(""))),
                    _ => None,
                })
                .collect();
            if m["stopReason"].as_str() == Some("error") {
                out.push(event(
                    "error",
                    "",
                    m["errorMessage"].as_str().unwrap_or("Run failed"),
                ));
            }
            if !m["usage"].is_null() {
                out.push(AgentEvent {
                    data: Some(m["usage"].clone()),
                    ..event("usage", "", "")
                });
            }
            out
        }
        "tool_execution_start" => vec![event(
            "tool",
            v["toolName"].as_str().unwrap_or("tool"),
            summarize_args(&v["args"]),
        )],
        "tool_execution_end" => {
            vec![result_event(
                "",
                text_of(&v["result"]["content"]),
                v["isError"].as_bool() != Some(true),
            )]
        }
        "auto_retry_start" => vec![event(
            "status",
            "重试",
            v["errorMessage"].as_str().unwrap_or(""),
        )],
        "compaction_start" => vec![event(
            "status",
            "压缩上下文",
            v["reason"].as_str().unwrap_or(""),
        )],
        _ => vec![],
    }
}

// ── Running a stage ──────────────────────────────────────────────────────────

pub fn events_path(dir: &Path, run_id: &str) -> PathBuf {
    dir.join(".yunpao").join(format!("{run_id}.jsonl"))
}

pub fn running_run(dir: &Path) -> Option<String> {
    RUNNING.lock().unwrap().get(dir).map(|r| r.run_id.clone())
}

pub struct StartOpts<'a> {
    pub project: &'a Path,
    pub slug: &'a str,
    pub stage: Stage,
    pub feedback: &'a str,
    /// Ideas stage only: revise idea.json for the user's selected candidate.
    pub refine: bool,
}

/// Start a stage in the background. Returns the run id.
pub fn start(o: StartOpts) -> Result<String> {
    let dir = topic_dir(o.project, o.slug)?;
    let topic = load_topic(&dir)?;
    if o.stage == Stage::Ideas {
        require_stage_ready(&topic, Stage::Papers)?;
    } else if o.stage == Stage::Experiments {
        require_stage_ready(&topic, Stage::Papers)?;
        require_stage_ready(&topic, Stage::Ideas)?;
        ensure!(topic.selected.is_some(), "Select an idea candidate before continuing");
    }
    match o.stage {
        Stage::Papers => {}
        Stage::Ideas => ensure!(
            read_json(&dir.join("papers/papers.json")).is_some_and(|v| v["papers"].is_array()),
            "No paper list found (papers/papers.json). Complete the papers stage first"
        ),
        Stage::Experiments => {
            let idea = read_json(&dir.join("ideas/idea.json"))
                .filter(|v| v.is_object())
                .context("No valid plan found (ideas/idea.json). Complete the ideas stage first")?;
            if let Some(sel) = &topic.selected {
                ensure!(
                    idea["candidate_id"].as_str() == Some(&sel.candidate),
                    "The plan does not match the selected idea. Finish revising it before running experiments"
                );
            }
        }
    }
    if o.refine {
        ensure!(
            o.stage == Stage::Ideas && topic.selected.is_some(),
            "No research idea selected"
        );
    }

    let config = AgentsConfig::load();
    let agent = config.agent_for(o.stage);
    let spec = config
        .all_agents()
        .remove(&agent)
        .context("agent not found")?;
    ensure!(!spec.command.is_empty(), "Agent {agent} has no command configured");
    if find_in_path(&spec.command[0]).is_none() {
        bail!(
            "Command `{}` not found. Install it or choose another agent for this stage",
            spec.command[0]
        );
    }

    let run_id = format!(
        "{}-{}-{}",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        o.stage.key(),
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    );
    let dir_rel = format!("research/{}", o.slug);
    let prompt = build_prompt(
        o.stage, &dir_rel, &dir, &topic, o.feedback, &run_id, o.refine,
    );

    {
        // Use the same lock order as selection/load so an idea cannot change between
        // building the prompt and reserving this topic for the agent.
        let _g = STATE_LOCK.lock().unwrap();
        let mut running = RUNNING.lock().unwrap();
        if let Some(r) = running.get(&dir) {
            bail!(
                "This topic already has a stage running ({}). Wait for it to finish or stop it first",
                r.run_id
            );
        }
        let current: Topic = serde_json::from_str(&std::fs::read_to_string(topic_file(&dir))?)?;
        ensure!(
            current.selected == topic.selected,
            "The selected idea has changed. Start this stage again"
        );
        running.insert(
            dir.clone(),
            Running {
                run_id: run_id.clone(),
                pid: 0,
                stopped: false,
            },
        );
    }
    // Record the run before starting the agent, so even an instant exit is recorded.
    let rec = RunRecord {
        id: run_id.clone(),
        stage: o.stage,
        agent: agent.clone(),
        feedback: if o.refine {
            topic
                .selected
                .as_ref()
                .map(|s| format!("修订为候选 {}。{}", s.candidate, s.note))
                .unwrap_or_default()
        } else {
            o.feedback.trim().to_string()
        },
        refine: o.refine,
        started_at: now(),
        ended_at: None,
        status: "running".into(),
        exit_code: None,
        missing: vec![],
        usage: None,
    };
    let started = (|| -> Result<u32> {
        std::fs::create_dir_all(dir.join(".yunpao"))?;
        std::fs::write(
            dir.join(".yunpao").join(format!("{run_id}.prompt.md")),
            &prompt,
        )?;
        update_topic(&dir, |t| {
            // A fresh ideas run writes new candidates; a choice among the old ones no longer applies.
            if o.stage == Stage::Ideas && !o.refine {
                t.selected = None;
            }
            t.runs.push(rec)
        })?;
        spawn(&dir, o.project, &run_id, o.stage, &spec, &prompt)
    })();
    match started {
        Ok(pid) => {
            if let Some(r) = RUNNING.lock().unwrap().get_mut(&dir) {
                r.pid = pid;
            }
            Ok(run_id)
        }
        Err(e) => {
            let _ = update_topic(&dir, |t| {
                if let Some(r) = t.runs.iter_mut().find(|r| r.id == run_id) {
                    r.status = "failed".into();
                    r.ended_at = Some(now());
                }
            });
            RUNNING.lock().unwrap().remove(&dir);
            Err(e)
        }
    }
}

fn spawn(
    dir: &Path,
    project: &Path,
    run_id: &str,
    stage: Stage,
    spec: &AgentSpec,
    prompt: &str,
) -> Result<u32> {
    let cache = yunpao_dir(dirs::cache_dir());
    let config = yunpao_dir(dirs::config_dir());
    let uses_arg = spec.command.iter().any(|a| a.contains("{prompt}"));
    let argv: Vec<String> = spec
        .command
        .iter()
        .map(|a| {
            a.replace("{yunpao_cache}", &cache)
                .replace("{yunpao_config}", &config)
                .replace("{prompt}", prompt)
        })
        .collect();

    let mut cmd = Command::new(find_in_path(&argv[0]).unwrap_or_else(|| PathBuf::from(&argv[0])));
    cmd.args(&argv[1..])
        .current_dir(project)
        .stdin(if uses_arg {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Own process group, so stopping also ends the shells and scripts the agent started.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let started = std::time::SystemTime::now();
    let mut child = cmd
        .spawn()
        .with_context(|| format!("Could not start `{}`", argv[0]))?;
    let pid = child.id();

    if let Some(mut stdin) = child.stdin.take() {
        let prompt = prompt.to_string();
        std::thread::spawn(move || {
            let _ = stdin.write_all(prompt.as_bytes());
        });
    }

    let stderr_tail = std::sync::Arc::new(Mutex::new(Vec::<String>::new()));
    let raw_path = dir.join(".yunpao").join(format!("{run_id}.raw.log"));
    if let Some(stderr) = child.stderr.take() {
        let tail = stderr_tail.clone();
        let path = dir.join(".yunpao").join(format!("{run_id}.stderr.log"));
        std::thread::spawn(move || {
            let mut f = std::fs::File::create(path).ok();
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                if let Some(f) = f.as_mut() {
                    let _ = writeln!(f, "{line}");
                }
                let mut t = tail.lock().unwrap();
                t.push(line);
                if t.len() > 30 {
                    t.remove(0);
                }
            }
        });
    }

    let stdout = child.stdout.take().context("no stdout")?;
    let dir = dir.to_path_buf();
    let run_id = run_id.to_string();
    let format = spec.format;
    std::thread::spawn(move || {
        let events = events_path(&dir, &run_id);
        let mut out = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&events)
            .ok();
        let mut raw = std::fs::File::create(&raw_path).ok();
        let mut parser = Parser::new(format);
        let mut usage: Option<Value> = None;
        let mut write = |evs: Vec<AgentEvent>, usage: &mut Option<Value>| {
            for e in evs {
                if e.kind == "usage" {
                    *usage = e.data.clone();
                }
                if let Some(f) = out.as_mut() {
                    let _ = writeln!(f, "{}", serde_json::to_string(&e).unwrap_or_default());
                }
            }
        };
        // Lines can be long (whole file contents); read as bytes so bad UTF-8 can't stop us.
        let mut reader = BufReader::new(stdout);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let line = String::from_utf8_lossy(&buf);
            if let Some(f) = raw.as_mut() {
                let _ = f.write_all(line.as_bytes());
            }
            write(parser.line(line.trim_end_matches('\n')), &mut usage);
        }
        write(parser.finish(), &mut usage);

        let status = child.wait().ok();
        let code = status.and_then(|s| s.code());
        let stopped = RUNNING
            .lock()
            .unwrap()
            .get(&dir)
            .is_some_and(|r| r.run_id == run_id && r.stopped);
        let missing = if stopped {
            vec![]
        } else {
            check_outputs(stage, &dir, &run_id, started)
        };

        let mut tail_evs = vec![];
        let state = if stopped {
            tail_evs.push(event("status", "已停止", "你停止了这个阶段"));
            "stopped"
        } else if code != Some(0) {
            let tail = stderr_tail.lock().unwrap().join("\n");
            tail_evs.push(event(
                "error",
                &format!(
                    "Agent exited with code {}",
                    code.map(|c| c.to_string()).unwrap_or("?".into())
                ),
                clip(&tail, 3000),
            ));
            "failed"
        } else if !missing.is_empty() {
            tail_evs.push(event(
                "error",
                "Output validation failed",
                format!(
                    "The agent exited, but this run's outputs are missing, outdated, or invalid:\n{}",
                    missing.join("\n")
                ),
            ));
            "failed"
        } else {
            tail_evs.push(event("status", "完成", "输出文件都已生成"));
            "done"
        };
        write(tail_evs, &mut usage);
        let _ = update_topic(&dir, |t| {
            if let Some(r) = t.runs.iter_mut().find(|r| r.id == run_id) {
                r.status = state.into();
                r.exit_code = code;
                r.ended_at = Some(now());
                r.missing = missing.clone();
                r.usage = usage.clone();
            }
        });
        RUNNING.lock().unwrap().remove(&dir);
    });
    Ok(pid)
}

/// Stop the stage running for this topic (the whole process group).
pub fn stop(dir: &Path) -> Result<()> {
    let pid = {
        let mut running = RUNNING.lock().unwrap();
        let r = running.get_mut(dir).context("No stage is running")?;
        ensure!(r.pid != 0, "The agent is still starting. Try stopping it again in a moment");
        r.stopped = true;
        r.pid
    };
    let _ = Command::new("kill")
        .arg("-TERM")
        .arg(format!("-{pid}"))
        .status();
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(5));
        // Only if that same run is still going (the group id could be reused later).
        if RUNNING
            .lock()
            .unwrap()
            .get(&dir)
            .is_some_and(|r| r.pid == pid)
        {
            let _ = Command::new("kill")
                .arg("-KILL")
                .arg(format!("-{pid}"))
                .stderr(Stdio::null())
                .status();
        }
    });
    Ok(())
}

/// End every running stage (used when the dashboard exits: agents run in their own
/// process groups, so the terminal's Ctrl-C does not reach them).
pub fn stop_all() {
    let pids: Vec<u32> = RUNNING
        .lock()
        .unwrap()
        .values_mut()
        .filter(|r| r.pid != 0)
        .map(|r| {
            r.stopped = true;
            r.pid
        })
        .collect();
    for pid in pids {
        let _ = Command::new("kill")
            .arg("-TERM")
            .arg(format!("-{pid}"))
            .status();
    }
}

/// Events of a run from line `after` on.
pub fn read_events(dir: &Path, run_id: &str, after: usize) -> (Vec<Value>, usize) {
    let Ok(f) = std::fs::File::open(events_path(dir, run_id)) else {
        return (vec![], after);
    };
    let mut out = vec![];
    for (n, line) in BufReader::new(f).lines().map_while(Result::ok).enumerate() {
        // A partially written last line is skipped and read again next time.
        if n >= after {
            match serde_json::from_str::<Value>(&line) {
                Ok(v) => out.push(v),
                Err(_) => break,
            }
        }
    }
    let next = after + out.len();
    (out, next)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Workspace(PathBuf);

    impl Workspace {
        fn new() -> Self {
            let project =
                std::env::temp_dir().join(format!("yunpao-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&project).unwrap();
            Self(project)
        }

        fn write(&self, path: &str, text: &str) {
            let path = self.0.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
    }

    impl Drop for Workspace {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn record(id: &str, stage: Stage, status: &str) -> RunRecord {
        RunRecord {
            id: id.into(),
            stage,
            agent: "test".into(),
            feedback: String::new(),
            refine: false,
            started_at: now(),
            ended_at: None,
            status: status.into(),
            exit_code: None,
            missing: vec![],
            usage: None,
        }
    }

    #[test]
    fn artifact_status_tracks_latest_attempt_and_its_plan() {
        let w = Workspace::new();
        let slug = create_topic(&w.0, "Outcome states", "").unwrap();
        let dir = research_root(&w.0).join(&slug);
        let rel = format!("research/{slug}");
        w.write(
            &format!("{rel}/ideas/idea.json"),
            r#"{"candidate_id":"c2"}"#,
        );
        for id in ["new", "old"] {
            // Filesystem creation order deliberately differs from run order.
            w.write(
                &format!("{rel}/experiments/{id}/report.md"),
                "An actual report",
            );
            w.write(
                &format!("{rel}/experiments/{id}/idea.snapshot.json"),
                r#"{"candidate_id":"c2"}"#,
            );
            w.write(
                &format!("{rel}/experiments/{id}/metrics.json"),
                r#"{"status":"complete"}"#,
            );
        }
        update_topic(&dir, |t| {
            t.runs = vec![
                record("old", Stage::Experiments, "done"),
                record("new", Stage::Experiments, "failed"),
            ]
        })
        .unwrap();
        let a = artifacts(&dir);
        assert_eq!(a["experiments"][0]["id"], "new");
        assert_eq!(a["experiments"][0]["status"], "failed");
        assert_eq!(a["experiments"][1]["status"], "complete");
        update_topic(&dir, |t| t.runs[1].status = "done".into()).unwrap();
        w.write(
            &format!("{rel}/experiments/new/metrics.json"),
            r#"{"status":"incomplete"}"#,
        );
        assert_eq!(artifacts(&dir)["experiments"][0]["status"], "incomplete");
        w.write(
            &format!("{rel}/ideas/idea.json"),
            r#"{"candidate_id":"c3"}"#,
        );
        assert_eq!(artifacts(&dir)["experiments"][0]["matches_idea"], false);
        std::fs::remove_file(dir.join("experiments/new/idea.snapshot.json")).unwrap();
        assert!(artifacts(&dir)["experiments"][0]["matches_idea"].is_null());
    }

    #[test]
    fn failed_or_newer_upstream_run_blocks_old_ideas() {
        let w = Workspace::new();
        let slug = create_topic(&w.0, "Dependencies", "").unwrap();
        let dir = research_root(&w.0).join(&slug);
        let mut t = load_topic(&dir).unwrap();
        t.runs = vec![
            record("papers", Stage::Papers, "done"),
            record("ideas", Stage::Ideas, "done"),
        ];
        assert!(require_stage_ready(&t, Stage::Ideas).is_ok());
        t.runs.push(record("new-papers", Stage::Papers, "failed"));
        assert!(require_stage_ready(&t, Stage::Papers).is_err());
        assert!(require_stage_ready(&t, Stage::Ideas).is_err());
        t.runs.last_mut().unwrap().status = "done".into();
        assert!(require_stage_ready(&t, Stage::Ideas).is_err());
        t.runs.push(record("revised", Stage::Ideas, "done"));
        assert!(require_stage_ready(&t, Stage::Ideas).is_ok());
    }

    #[test]
    fn topic_paths_cannot_escape_the_research_root() {
        let w = Workspace::new();
        for invalid in ["..", ".", "../outside", "/tmp/outside", ""] {
            assert!(topic_dir(&w.0, invalid).is_err());
        }
        let slug = create_topic(&w.0, "Legitimate topic", "").unwrap();
        assert!(topic_dir(&w.0, &slug).is_ok());
        #[cfg(unix)]
        {
            let outside = Workspace::new();
            std::os::unix::fs::symlink(&outside.0, research_root(&w.0).join("linked")).unwrap();
            assert!(topic_dir(&w.0, "linked").is_err());
        }
    }

    #[test]
    fn rerun_cannot_pass_with_old_outputs() {
        let w = Workspace::new();
        w.write("papers/papers.json", r#"{"papers":[]}"#);
        w.write("papers/survey.md", "Previous survey");
        let future = std::time::SystemTime::now() + std::time::Duration::from_secs(1);
        assert_eq!(check_outputs(Stage::Papers, &w.0, "run", future).len(), 2);
        let start = std::time::SystemTime::now();
        w.write("papers/papers.json", r#"{"papers":[]}"#);
        w.write("papers/survey.md", "Current survey");
        assert!(check_outputs(Stage::Papers, &w.0, "run", start).is_empty());
        w.write("papers/papers.json", "[]");
        assert!(!check_outputs(Stage::Papers, &w.0, "run", start).is_empty());
    }

    #[test]
    fn experiment_requires_plan_metrics_and_logs_for_this_run() {
        let w = Workspace::new();
        let start = std::time::SystemTime::now();
        w.write("experiments/old/report.md", "An unrelated report");
        w.write("experiments/current/report.md", "Real results");
        assert_eq!(
            check_outputs(Stage::Experiments, &w.0, "current", start).len(),
            4
        );
        w.write(
            "experiments/current/metrics.json",
            r#"{"status":"incomplete"}"#,
        );
        w.write(
            "experiments/current/experiment-plan.json",
            r#"{"seeds":[1,2]}"#,
        );
        w.write("experiments/current/logs/run.log", "Run exited 0");
        w.write(
            "experiments/current/idea.snapshot.json",
            r#"{"candidate_id":"c1"}"#,
        );
        assert!(check_outputs(Stage::Experiments, &w.0, "current", start).is_empty());
    }

    #[test]
    fn selection_must_exist_and_match_the_revised_plan() {
        let w = Workspace::new();
        let slug = create_topic(&w.0, "Test topic", "CPU").unwrap();
        let dir = research_root(&w.0).join(&slug);
        let base = format!("research/{slug}/ideas");
        let start = std::time::SystemTime::now();
        w.write(
            &format!("{base}/candidates.json"),
            r#"{"candidates":[{"id":"c1"},{"id":"c2"}]}"#,
        );
        w.write(&format!("{base}/idea.json"), r#"{"candidate_id":"c1"}"#);
        w.write(&format!("{base}/ideas.md"), "Candidate comparison");
        assert!(select_candidate(&dir, "missing", "").is_err());
        select_candidate(&dir, "c2", "Change representation").unwrap();
        assert_eq!(check_outputs(Stage::Ideas, &dir, "run", start).len(), 1);
        assert!(start_stage_for_test(&w.0, &slug, Stage::Experiments).is_err());
        w.write(&format!("{base}/idea.json"), r#"{"candidate_id":"c2"}"#);
        assert!(check_outputs(Stage::Ideas, &dir, "run", start).is_empty());
        RUNNING.lock().unwrap().insert(
            dir.clone(),
            Running {
                run_id: "busy".into(),
                pid: 0,
                stopped: false,
            },
        );
        assert!(select_candidate(&dir, "c1", "").is_err());
        RUNNING.lock().unwrap().remove(&dir);
    }

    fn start_stage_for_test(project: &Path, slug: &str, stage: Stage) -> Result<String> {
        start(StartOpts {
            project,
            slug,
            stage,
            feedback: "",
            refine: false,
        })
    }

    #[cfg(unix)]
    #[test]
    fn zero_exit_without_artifacts_fails_and_stop_ends_the_process() {
        let w = Workspace::new();
        let slug = create_topic(&w.0, "Process lifecycle", "").unwrap();
        let dir = research_root(&w.0).join(slug);
        for (id, command, expected) in [
            ("missing", "cat >/dev/null; echo done", "failed"),
            ("cancel", "cat >/dev/null; sleep 60", "stopped"),
        ] {
            update_topic(&dir, |t| {
                t.runs.push(RunRecord {
                    id: id.into(),
                    stage: Stage::Papers,
                    agent: "test".into(),
                    feedback: String::new(),
                    refine: false,
                    started_at: now(),
                    ended_at: None,
                    status: "running".into(),
                    exit_code: None,
                    missing: vec![],
                    usage: None,
                })
            })
            .unwrap();
            RUNNING.lock().unwrap().insert(
                dir.clone(),
                Running {
                    run_id: id.into(),
                    pid: 0,
                    stopped: false,
                },
            );
            let spec = AgentSpec {
                command: s(&["/bin/sh", "-c", command]),
                format: Format::Text,
            };
            let pid = spawn(&dir, &w.0, id, Stage::Papers, &spec, "test prompt").unwrap();
            if expected == "stopped" {
                RUNNING.lock().unwrap().get_mut(&dir).unwrap().pid = pid;
                stop(&dir).unwrap();
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while running_run(&dir).is_some() {
                assert!(
                    std::time::Instant::now() < deadline,
                    "agent process did not finish"
                );
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let t = load_topic(&dir).unwrap();
            assert_eq!(t.runs.last().unwrap().status, expected);
            assert!(!read_events(&dir, id, 0).0.is_empty());
        }
    }

    #[test]
    fn codex_lines() {
        let mut p = Parser::new(Format::Codex);
        let e = p.line(r#"{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"/bin/zsh -lc ls","aggregated_output":"","exit_code":null,"status":"in_progress"}}"#);
        assert_eq!(e[0].kind, "tool");
        assert_eq!(e[0].text, "ls");
        let e = p.line(r#"{"type":"item.started","item":{"type":"command_execution","command":"/bin/zsh -lc \"python -c \\\"print(1)\\\"\""}}"#);
        assert_eq!(e[0].text, r#"python -c "print(1)""#);
        let e = p.line(r#"{"type":"item.completed","item":{"id":"item_1","type":"command_execution","command":"/bin/zsh -lc ls","aggregated_output":"a\n","exit_code":2,"status":"completed"}}"#);
        assert_eq!(e[0].ok, Some(false));
        let e = p.line(r#"{"type":"item.completed","item":{"id":"item_3","type":"agent_message","text":"done"}}"#);
        assert_eq!(e[0].text, "done");
        let e = p
            .line(r#"{"type":"turn.completed","usage":{"input_tokens":38299,"output_tokens":72}}"#);
        assert_eq!(e[0].kind, "usage");
    }

    #[test]
    fn gemini_deltas_join() {
        let mut p = Parser::new(Format::Gemini);
        assert!(p.line(r#"{"type":"message","timestamp":"t","role":"assistant","content":"Hel","delta":true}"#).is_empty());
        assert!(p.line(r#"{"type":"message","timestamp":"t","role":"assistant","content":"lo","delta":true}"#).is_empty());
        let e = p.line(r#"{"type":"tool_use","timestamp":"t","tool_name":"run_shell_command","tool_id":"1","parameters":{"command":"ls"}}"#);
        assert_eq!(e[0].text, "Hello");
        assert_eq!(e[1].text, "ls");
        let e = p.line(r#"{"type":"tool_result","timestamp":"t","tool_id":"1","status":"error","error":{"type":"x","message":"nope"}}"#);
        assert_eq!((e[0].ok, e[0].text.as_str()), (Some(false), "nope"));
    }

    #[test]
    fn claude_and_pi() {
        let mut p = Parser::new(Format::Claude);
        let e = p.line(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"hi"},{"type":"tool_use","name":"Bash","input":{"command":"ls"}}]}}"#);
        assert_eq!((e[0].text.as_str(), e[1].title.as_str()), ("hi", "Bash"));
        let e = p.line(r#"{"type":"user","message":{"content":[{"type":"tool_result","content":[{"type":"text","text":"out"}],"is_error":false}]}}"#);
        assert_eq!(e[0].text, "out");

        let mut p = Parser::new(Format::Pi);
        let e = p.line(r#"{"type":"tool_execution_start","toolCallId":"c","toolName":"bash","args":{"command":"ls -la"}}"#);
        assert_eq!(e[0].text, "ls -la");
        let e = p.line(r#"{"type":"tool_execution_end","toolCallId":"c","toolName":"bash","result":{"content":[{"type":"text","text":"x"}],"details":{}},"isError":false}"#);
        assert_eq!(e[0].text, "x");
        let e = p.line(r#"{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"done"}],"stopReason":"stop"}}"#);
        assert_eq!(e[0].text, "done");
    }

    #[test]
    fn slugs() {
        assert_eq!(slugify("Efficient LoRA for ViT!"), "efficient-lora-for-vit");
        assert!(slugify("中文主题").starts_with("research-"));
    }
}
