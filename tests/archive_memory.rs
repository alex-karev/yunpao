use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread};
use tempfile::tempdir;
use yunpao::{archive, memory};

fn write(root: &Path, name: &str, bytes: impl AsRef<[u8]>) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn example(project: &Path, status: &str) {
    let dir = project.join("research/trial");
    let topic = json!({"topic":"采样实验","created_at":"2026-01-01","runs":[
        {"id":"r1","stage":"experiments","agent":"fixture","started_at":"2026-01-01","status":status}
    ]});
    write(&dir, "yunpao.json", topic.to_string());
    let run = dir.join("experiments/r1");
    write(&run, "idea.snapshot.json", r#"{"candidate_id":"idea-1"}"#);
    write(&run, "experiment-plan.json", r#"{"seed":17}"#);
    write(
        &run,
        "metrics.json",
        r#"{"status":"complete","samples":12}"#,
    );
    write(&run, "report.md", "This is the original report.");
    write(&run, "logs/trial.log", "Observed twelve samples.");
    write(&run, "raw/output.bin", [0_u8, 255, 18]);
    write(&run, "memory.md", "固定抽样种子。依据为 logs/trial.log。");
}

fn cli(project: &Path, library: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_yunpao"))
        .args(args)
        .current_dir(project)
        .env("YUNPAO_MEMORY_DIR", library)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn frozen_files_survive_removal_of_original_and_verification_detects_changes() {
    let tmp = tempdir().unwrap();
    let dir = tmp.path();
    example(dir, "done");
    let a = archive::save(dir, "trial", "r1", "", &["CPU".into(), "cpu".into()]).unwrap();
    assert_eq!(a.summary.outcome, "complete");
    assert!(a.missing.is_empty());
    assert_eq!(a.summary.tags, ["CPU"]);
    assert_eq!(archive::verify(dir, "trial", "r1").unwrap(), 7);
    fs::remove_dir_all(dir.join("research/trial/experiments")).unwrap();
    assert_eq!(
        archive::save(dir, "trial", "r1", "later note", &[])
            .unwrap()
            .summary
            .id,
        a.summary.id
    );
    assert_eq!(
        archive::report(dir, "trial", "r1").unwrap().as_deref(),
        Some("This is the original report.")
    );
    let hits = archive::list(dir, Some("trial"), "抽样 cpu").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(
        fs::read(dir.join(&hits[0].directory).join("files/raw/output.bin")).unwrap(),
        [0, 255, 18]
    );
    write(
        &dir.join(a.summary.directory),
        "files/raw/output.bin",
        [0, 12, 18],
    );
    assert!(
        archive::verify(dir, "trial", "r1")
            .unwrap_err()
            .to_string()
            .contains("raw/output.bin")
    );
}

#[test]
fn partial_failed_and_legacy_runs_keep_their_evidence_boundaries() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let failed = root.join("failed");
    example(&failed, "failed");
    fs::remove_dir_all(failed.join("research/trial/experiments")).unwrap();
    let a = archive::save(&failed, "trial", "r1", "进程在产物写出前失败", &[]).unwrap();
    assert_eq!((a.summary.outcome.as_str(), a.files.len()), ("failed", 0));
    assert!(a.missing.contains(&"report.md".to_string()));

    let partial = root.join("partial");
    example(&partial, "done");
    write(
        &partial,
        "research/trial/experiments/r1/metrics.json",
        r#"{"status":"incomplete"}"#,
    );
    assert_eq!(
        archive::save(&partial, "trial", "r1", "", &[])
            .unwrap()
            .summary
            .outcome,
        "incomplete"
    );

    let old = root.join("legacy");
    fs::create_dir_all(old.join("research/trial/experiments/r1")).unwrap();
    assert!(archive::save(&old, "trial", "r1", "", &[]).is_err());
    write(
        &old,
        "research/trial/experiments/r1/report.md",
        "Original legacy result",
    );
    let a = archive::save(&old, "trial", "r1", "", &[]).unwrap();
    assert_eq!(
        (a.summary.outcome.as_str(), a.summary.lesson.as_str()),
        ("unverified", "Original legacy result")
    );
    let changed = root.join("changed");
    example(&changed, "done");
    fs::remove_file(changed.join("research/trial/experiments/r1/experiment-plan.json")).unwrap();
    assert_eq!(
        archive::save(&changed, "trial", "r1", "", &[])
            .unwrap()
            .summary
            .outcome,
        "unverified"
    );
}

#[test]
fn refuses_unfinished_runs_and_invalid_identifiers() {
    let tmp = tempdir().unwrap();
    example(tmp.path(), "running");
    assert!(archive::save(tmp.path(), "trial", "r1", "", &[]).is_err());
    assert!(archive::save(tmp.path(), "..", "r1", "", &[]).is_err());
    assert!(archive::save(tmp.path(), "trial", "../r1", "", &[]).is_err());
    assert!(archive::list(tmp.path(), None, "").unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn unsupported_link_leaves_no_partial_archive_and_retry_works() {
    let tmp = tempdir().unwrap();
    example(tmp.path(), "done");
    let run = tmp.path().join("research/trial/experiments/r1");
    std::os::unix::fs::symlink(tmp.path(), run.join("linked-dir")).unwrap();
    assert!(archive::save(tmp.path(), "trial", "r1", "", &[]).is_err());
    let archives = tmp.path().join("research/trial/archives");
    assert_eq!(fs::read_dir(archives).unwrap().count(), 0);
    fs::remove_file(run.join("linked-dir")).unwrap();
    assert!(archive::save(tmp.path(), "trial", "r1", "", &[]).is_ok());
}

#[test]
fn personal_notes_persist_across_projects_and_promotions_keep_their_source() {
    let tmp = tempdir().unwrap();
    let library = tmp.path().join("personal");
    let p = tmp.path().join("one");
    let q = tmp.path().join("two");
    example(&p, "done");
    example(&q, "done");
    for project in [&p, &q] {
        cli(
            project,
            &library,
            &["archive", "save", "trial", "r1", "--tag", "采样"],
        );
    }
    assert_eq!(cli(&p, &library, &["memory", "list"]), json!([]));
    assert!(!library.exists());
    let n = cli(&p, &library, &["memory", "promote", "trial", "r1"]);
    let id = n["id"].as_str().unwrap();
    let seen = cli(&q, &library, &["memory", "list", "--query", "采样 抽样"]);
    assert_eq!(
        seen[0]["source"]["project"],
        json!(p.canonicalize().unwrap())
    );
    cli(
        &q,
        &library,
        &[
            "memory",
            "edit",
            id,
            "更正",
            "小样本需要保留种子",
            "--tag",
            "复用",
        ],
    );
    let again = cli(&p, &library, &["memory", "promote", "trial", "r1"]);
    assert_eq!(again["text"], "小样本需要保留种子");
    assert_eq!(again["source"], n["source"]);
    assert_ne!(
        cli(&q, &library, &["memory", "promote", "trial", "r1"])["id"],
        id
    );
    cli(&q, &library, &["memory", "remove", id]);
    assert_eq!(
        cli(&p, &library, &["archive", "verify", "trial", "r1"])["verified_files"],
        7
    );
    let manual = cli(
        &q,
        &library,
        &["memory", "add", "数据划分", "按实体去重", "--tag", "检查"],
    );
    assert!(manual["source"].is_null());
    assert_eq!(
        cli(
            &p,
            &library,
            &["memory", "show", manual["id"].as_str().unwrap()]
        )["title"],
        "数据划分"
    );
}

#[test]
fn racing_saves_publish_one_snapshot_and_one_personal_entry() {
    let project = tempdir().unwrap();
    let library = tempdir().unwrap();
    example(project.path(), "done");
    thread::scope(|scope| {
        let workers: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    let a = archive::save(project.path(), "trial", "r1", "", &[]).unwrap();
                    memory::promote(library.path(), project.path(), &a.summary)
                        .unwrap()
                        .id
                })
            })
            .collect();
        let ids: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
        assert!(ids.iter().all(|id| id == &ids[0]));
    });
    assert_eq!(archive::list(project.path(), None, "").unwrap().len(), 1);
    assert_eq!(memory::list(library.path(), "").unwrap().len(), 1);
}
