<a id="readme-top"></a>

<!-- PROJECT SHIELDS -->
<!-- https://www.markdownguide.org/basic-syntax/#reference-style-links -->
[![Contributors][contributors-shield]][contributors-url]
[![Forks][forks-shield]][forks-url]
[![Stargazers][stars-shield]][stars-url]
[![Issues][issues-shield]][issues-url]
[![License][license-shield]][license-url]

<!-- PROJECT LOGO -->
<br />
<div align="center">
  <a href="https://github.com/alex-karev/yunpao">
    <img src="assets/logo.png" alt="Logo" width="100" height="100">
  </a>

  <h3 align="center">YunPao</h3>

  <p align="center">
    Session and task manager for remote builds, remote execution and machine learning
    <!-- <br /> -->
    <!-- <a href="https://github.com/alex-karev/yunpao"><strong>Explore the docs »</strong></a> -->
    <!-- <br /> -->
    <br />
    &middot;
    <a href="https://github.com/alex-karev/yunpao/issues/new?labels=bug&template=bug-report---.md">Report Bug</a>
    &middot;
    <a href="https://github.com/alex-karev/yunpao/issues/new?labels=enhancement&template=feature-request---.md">Request Feature</a>
  </p>
</div>

<!-- TABLE OF CONTENTS -->
<details>
  <summary>Table of Contents</summary>
  <ol>
    <li>
      <a href="#about-the-project">About The Project</a>
    </li>
    <li>
      <a href="#getting-started">Getting Started</a>
      <ul>
        <li><a href="#prerequisites">Prerequisites</a></li>
        <li><a href="#installation">Installation</a></li>
      </ul>
    </li>
    <li>
    <a href="#usage">Usage</a>
      <ul>
        <li><a href="#quick-start">Quick start</a></li>
        <li><a href="#web-dashboard">Web dashboard</a></li>
        <li><a href="#research-skills">Research skills</a></li>
        <li><a href="#how-it-works">How it works</a></li>
      </ul>
    </li>
    <li><a href="#roadmap">Roadmap</a></li>
    <li><a href="#contributing">Contributing</a></li>
    <li><a href="#ai-disclosure">AI Disclosure</a></li>
    <li><a href="#license">License</a></li>
    <li><a href="#contact">Contact</a></li>
    <li><a href="#acknowledgments">Acknowledgments</a></li>
  </ol>
</details>

<!-- ABOUT THE PROJECT -->
## About The Project

<div align="center">
  <a href="https://github.com/alex-karev/yunpao/blob/main/assets/demo.gif?raw=true">
      <img src="assets/demo.gif" alt="YunPao Demo" width="768">
  </a>
</div>

A CLI tool that helps syncing project files with remote server, run actions and commands in the background and download resulting artifacts. The main purpose is to offload heavy operations to a more powerful device. It can be used for running remote builds, machine learning and processing large amounts of data. Everything is done over SSH and the only requirement for a remote server is to have `rsync` installed.

**Features**:

* Lightweight and written in Rust.
* Fire-and-forget: all actions are running in the background, no need keeping SSH connection open or keeping your machine on.
* Watch logs in real-time, disconnect and reconnect any time you want.
* Fine-grained control over which artifacts are downloaded in the end.
* Supports multiple sessions with multiple servers at the same time.
* Advanced environment configuration with per-project variables via dotenv file, per-server variables and system-wide variables.
* Server and session manager included.
* Web dashboard for remote jobs, logs, NVIDIA GPU monitoring and SSH terminals.
* Works with any Linux server. No server-side configuration needed aside from installing `rsync`.
* Does not clutter your system (both local and remote). Operates entirely in `~/.cache/yunpao` and can be removed any time.
* Simple and well-documented configuration format.
* Can be used in non-interactive manner with your AI agent of choice.

> The name comes from Chinese "云跑", where "云" means "cloud" and "跑" means "run".

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<!-- GETTING STARTED -->
## Getting Started

### Prerequisites

1. Install [rust compiler](https://rust-lang.org/tools/install/).
2. Install openssh client and rsync:

```sh
# For Ubuntu/Debian:
sudo apt install openssh-client rsync

# For CentOS/RHEL/Fedora:
sudo yum install openssh-clients rsync

# For Alpine:
sudo apk add openssh-client rsync
```

### Installation

Cargo:

```sh
git clone https://github.com/alex-karev/yunpao.git
cd yunpao
cargo install --path .
```

Arch:

```sh
curl -O https://raw.githubusercontent.com/alex-karev/yunpao/main/PKGBUILD
makepkg -si
```

Debian/Ubuntu:

```sh
cargo install cargo-deb
git clone https://github.com/alex-karev/yunpao.git
cd yunpao
cargo-deb
sudo dpkg -i target/debian/yunpao_*.deb  
```

*Pre-build releases will come later in the future*

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<!-- USAGE EXAMPLES -->
## Usage

### Quick Start

```sh
cd myproject
yunpao init
yunpao server new
yunpao session new
yunpao run --watch myaction
yunpao pull
```

1. Open your project in terminal.
2. Run `yunpao init` to create `yunpao.toml`. Set actions and artifacts to be downloaded (*read comments in it for more details*).
3. Add new server via `yunpao server add`.
4. Start new session via `yunpao session new`. Choose the server you've added.
5. Run action on remote server with `yunpao run [actionname]`.
6. See logs with `yunpao logs [actionname]` or watch it real-time using `yunpao watch [actionname]`.
7. Download artifacts using `yunpao pull`.

> Run `yunpao --help` for more examples. You can also run each sub-command with `--help` flag to get more details.

> WARNING: `yunpao push|run` uploads everything except for `.git` directory or patterns listed in `.gitignore`, while `yunpao pull` only downloads files specified in "artifacts" section in `yunpao.toml`

### Web dashboard

From a project directory containing `yunpao.toml`, launch the dashboard:

```sh
yunpao ui
```

The dashboard opens in your browser at `http://localhost:8080`. It listens on localhost only. Use `yunpao ui --port 8081` to choose another port, or `yunpao ui --no-open` to open the URL manually. Stop the dashboard with Ctrl+C.

Use the dashboard to view servers and sessions, import SSH hosts, monitor NVIDIA GPU usage, submit and stop jobs, inspect logs and job history, pull results, and open an SSH terminal. It also includes a job queue and an optional AI assistant.

<div align="center">
  <img src="assets/ui.png" alt="YunPao web dashboard" width="768">
</div>

### Research skills

Three agent stages organize research into paper collection, idea development, and experiments. A fourth skill archives a finished run and records lessons for reuse. The instructions are written in Chinese.

| Stage | Skill | Outputs in the research directory |
| --- | --- | --- |
| Collect papers | [research-collect-papers](skills/research-collect-papers/SKILL.md) | `papers/papers.json` and `papers/survey.md`: source-linked papers, method comparisons, and research gaps |
| Develop ideas | [research-generate-ideas](skills/research-generate-ideas/SKILL.md) | `ideas/ideas.md` and `ideas/idea.json`: candidate comparisons, a testable hypothesis, and a minimal experiment plan |
| Run experiments | [research-run-experiments](skills/research-run-experiments/SKILL.md) | `experiments/<run-id>/`: the frozen plan, metrics, logs, and an evidence-backed report |
| Archive an experiment | [research-archive-experiments](skills/research-archive-experiments/SKILL.md) | `archives/<run-id>/`: a copy of the evidence, checksums, run status, lesson and tags |

Ask your AI agent to read the linked `SKILL.md` for the stage you need, or install that skill directory using your agent's skill-loading mechanism. Pass the preceding stage's output files as inputs. An experiment report can feed the next idea revision, and missing literature evidence can lead back to paper collection.

The experiment skill uses YunPao's existing server/session configuration and `run`, `logs` / `watch`, and `pull` commands for remote execution. Configure the experiment action and artifact paths in `yunpao.toml` first. Completion requires the planned results and their supporting evidence, including unsuccessful hypotheses; starting a background task alone is not completion.

#### Research workflow in the dashboard

`yunpao ui` opens on the **🔬 研究** (research) tab, a guided page that runs the three stages from the browser; the server and GPU dashboard is under **🖥 服务器**. YunPao starts an agent CLI installed on your computer for each stage, with the stage's skill built into the prompt, and shows what the agent does as it works. Each stage can use a different agent. For example, one model can develop ideas while another writes and runs the experiment code. Between stages you can read the collected papers and research gaps, choose one of the candidate ideas, and send feedback for the next run.

Built-in agents: `codex` (`codex exec --json`), `claude` (`claude -p --output-format stream-json`), `gemini` (`gemini --output-format stream-json`) and `pi` (`pi --mode json`). Each agent uses its own login and quota. Choose an agent for each stage in the page's settings dialog, or add your own agents in `agents.toml` next to YunPao's `config.toml`:

```toml
[stages]
papers = "gemini"
ideas = "gemini"
experiments = "codex-o3"

[agents.codex-o3]
command = ["codex", "exec", "--json", "-m", "o3", "--skip-git-repo-check", "-s", "workspace-write", "-"]
format = "codex"   # codex | claude | gemini | pi | text
```

YunPao replaces `{prompt}` in `command` with the stage prompt. If `command` contains no `{prompt}`, YunPao sends the prompt on stdin. Agents run in the project directory and write to `research/<topic>/`. After a stage ends, YunPao checks that its required outputs were written in this run and that JSON outputs parse as objects. Paper collection requires the paper catalog and survey; idea development requires the candidate list, matching idea and comparison notes; experiments require a report, metrics, frozen plan, `idea.snapshot.json` and execution logs under the assigned run ID. Old outputs cannot make an unsuccessful rerun pass. Each run's prompt, raw agent output and event log are kept in `research/<topic>/.yunpao/` so different agents can be compared.

Selecting another candidate first revises `idea.json`; experiments stay disabled until the plan matches your selection. A finished agent run means the expected artifacts passed these checks. Read the artifact's own `status` and report for research completeness: an `incomplete` result can still document missing resources or evidence. The experiment step is checked off only when the latest attempt reports `complete` and its snapshot matches the current idea. Failed reruns, older successful experiments and reports for a different idea do not complete the current step. Partial reports remain readable. After rerunning paper collection, regenerate ideas before proceeding; retrying an idea revision preserves the revision request.

The research dashboard also works in narrow windows, and report tables support keyboard scrolling. To check the workflow without spending agent quota, run `cargo test` and the browser regression script in `tests/research_dashboard.py` against an existing local demo (requires Playwright and Chrome). The script intercepts agent-start requests and does not modify research artifacts.

#### Experiment archives and personal memory

In **研究**, open an experiment's report or run record and choose **归档实验**. Review or enter the lesson and tags, then save. Open **档案与记忆 → 项目实验档案** to search by topic, run, keyword or tag, read the frozen report and verify its files. **将经验存入个人库** copies the lesson, tags and source reference into your local personal library. **个人记忆库** also supports adding, editing, searching, copying and deleting independent notes. A saved personal note stays available when you open another project. Choose **带入本课题的 idea 意见** to insert that one note into the editable feedback for a subsequent idea run.

From the project root, replace `TOPIC` with the directory name under `research/` and `RUN_ID` with the experiment directory name:

```sh
yunpao archive save TOPIC RUN_ID --tag sampling
yunpao archive list --query sampling
yunpao archive show TOPIC RUN_ID
yunpao archive verify TOPIC RUN_ID
yunpao memory promote TOPIC RUN_ID
yunpao memory list --query sampling
```

The snapshot lives in `research/TOPIC/archives/RUN_ID/`. Its `files/` directory contains the regular files from that experiment, including nested logs and raw outputs. `archive.json` records each file's SHA-256, the run record when available and any missing standard evidence. Existing snapshots retain their original bytes and lesson on retry. Symlinks and special files stop the save before the archive becomes visible. Large outputs require enough local disk space for a copy. To keep these project snapshots out of a remote sync, add `research/*/archives/` to the project’s `.gitignore`.

New experiment agents prepare an optional `memory.md` draft. The archive uses this draft or a short report excerpt, unless you supply `--lesson`. Earlier runs can be archived with the files they have. Failed runs retain their status, and runs without a matching execution record are marked `unverified`. Saving an active run returns an error. Retry after it finishes. `yunpao archive guide` prints the full skill.

Personal notes live under YunPao's local user data directory (`~/.local/share/yunpao/memory/` on Linux by default, `~/Library/Application Support/yunpao/memory/` on macOS). Set `YUNPAO_MEMORY_DIR` to an absolute path to choose another library. Personal notes enter the library when you add or promote them. Editing or deleting a personal note leaves its source archive intact.

The general [YunPao agent skill](SKILL.md) documents the CLI and links to these workflows.

### How it works

YunPao operates on Projects, Servers, Sessions and Actions:

* **Project** - your project described in `yunpao.toml`. Similar to `package.json` in NodeJS, project configuration determines commands to run when using `yunpao run`, artifacts to download when using `yunpao pull` etc.
* **Server** - remote server configuration stored globally in `~/.config/yunpao/config.toml`. Defines user, host, port and identity file to use for each remote server. Every server can be used across multiple projects and multiple sessions within one project.
* **Session** - specific environment, a link between project and server. Each project can have multiple sessions and they can be switched using `yunpao session switch`. When using `yunpao push` or `yunpao run`, project files are uploaded to `~/.cache/yunpao/sessions/[session_id]/working` directory on remote server, which resolves conflicts when dealing with multiple sessions using one server.
- **Action** - command specified in `yunpao.toml`. Executed on remote server using `yunpao run`. Only one instance of each action can be running during the same session. If you need to run 2 instances of the same action at the same time - switch sessions.

Servers and sessions can be managed using relevant sub-commands:

```
yunpao server list|new|delete|clear|ssh|copy-id
yunpao session list|new|delete|switch
```

See `yunpao server help` and `yunpao session help` for more details.

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<!-- ROADMAP -->
## Roadmap

- [x] Check for typos
- [x] Add Arch PKGBUILD
- [x] Write proper README
- [x] Open repo
- [x] Publish to crates.io
- [x] Add argument handling to `yunpao run`
- [x] Add demo screenshots
- [x] Add background running for `yunpao exec`
- [x] Fix error exit code after ctrl+c from watch
- [x] Add skill for agents
- [ ] Refactor `ssh.rs`

See the [open issues](https://github.com/alex-karev/yunpao/issues) for a full list of proposed features (and known issues).

<p align="right">(<a href="#readme-top">back to top</a>)</p>


<!-- CONTRIBUTING -->
## Contributing

Contributions are what make the open source community such an amazing place to learn, inspire, and create. Any contributions you make are **greatly appreciated**.

If you have a suggestion that would make this better, please fork the repo and create a pull request. You can also simply open an issue with the tag "enhancement".
Don't forget to give the project a star! Thanks again!

1. Fork the Project
2. Create your Feature Branch (`git checkout -b feature/AmazingFeature`)
3. Commit your Changes (`git commit -m 'Add some AmazingFeature'`)
4. Push to the Branch (`git push origin feature/AmazingFeature`)
5. Open a Pull Request

Vibe-coded, low quality AI contributions are **discouraged**.

### Top contributors:

<a href="https://github.com/alex-karev/yunpao/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=alex-karev/yunpao" alt="contrib.rocks image" />
</a>

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<!-- AI DISCLOSURE -->
## AI Disclosure

Earliest versions (before the UI update) were developed without any AI tools. AI was only used for getting unstuck while fighting the borrow-checker. Originally, this was a passion project made to practice writing Rust code and all AI contributions were discouraged.

However, considering the limited time and resources of the core contributors, we now accept contributions made with AI with the condition that they are of a **high quality** and **reviewed manually**. Low-quality, low-effort contributions are still **discouraged**, whether they were made with the help of AI or not.

AI was **NOT** used for the logo (source `.svg` file is available).
<!-- LICENSE -->
## License

Distributed under the GPL-3.0 License. See `LICENSE` for more information.

<p align="right">(<a href="#readme-top">back to top</a>)</p>



<!-- CONTACT -->
## Contact

Project Link: [https://github.com/alex-karev/yunpao](https://github.com/alex-karev/yunpao)

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<!-- ACKNOWLEDGMENTS -->
## Acknowledgments

* [Mainframer](https://github.com/buildfoundation/mainframer) - Inspiration for this project, awesome tool for remote builds, but lacks background task execution, server and session management. Much simpler version of what this project is aimed for.
* [Best-README-Template](https://github.com/othneildrew/Best-README-Template) - for readme template

<p align="right">(<a href="#readme-top">back to top</a>)</p>

<!-- MARKDOWN LINKS & IMAGES -->
<!-- https://www.markdownguide.org/basic-syntax/#reference-style-links -->
---

## Why yunpao instead of tmux?

tmux is a terminal multiplexer — it keeps a shell session alive on a remote machine. It was designed for interactive work, not for running automated workflows. yunpao is purpose-built for the same underlying need (long-running remote tasks) but solves it differently.

### tmux's shortcomings for ML / build workflows

| Problem | tmux | yunpao |
|---------|------|--------|
| **File sync** | You must `rsync` or `scp` manually every time you change code | `yunpao push` / `yunpao pull` are built in and tracked per session |
| **Session coupling** | Detaching from tmux still requires you to know which window/pane holds your process | Sessions are named and project-scoped; switch with one command |
| **Log persistence** | Logs live inside the tmux pane — close the terminal and scroll back is gone | yunpao streams logs to a file; `yunpao logs <action>` retrieves them any time |
| **Multi-server** | You open one SSH connection per server manually | yunpao registers servers by alias; `--server gpu-box` routes automatically |
| **Automation / scripting** | tmux `send-keys` is brittle and hard to script reliably | Every yunpao command is a first-class CLI call; scriptable from CI or cron |
| **Visibility** | No overview of what is running where across servers | `yunpao tui` shows all sessions and running tasks in a single panel; `yunpao ui` opens a web dashboard |
| **Natural language** | None | `yunpao ask "run the training job on the GPU server"` translates to the right command automatically |
| **Editor integration** | None | A VS Code extension exposes sessions, actions, and logs in the sidebar |

### In short

tmux answers: *"How do I keep this shell alive?"*  
yunpao answers: *"How do I manage my remote project, its data, its tasks, and its servers — from any machine, any editor?"*

yunpao is not a replacement for tmux at the shell level; it uses SSH under the hood just like tmux does. The difference is the layer it operates at: **workflow management** instead of terminal emulation.

---

[contributors-shield]: https://img.shields.io/github/contributors/alex-karev/yunpao.svg?style=for-the-badge
[contributors-url]: https://github.com/alex-karev/yunpao/graphs/contributors
[forks-shield]: https://img.shields.io/github/forks/alex-karev/yunpao.svg?style=for-the-badge
[forks-url]: https://github.com/alex-karev/yunpao/network/members
[stars-shield]: https://img.shields.io/github/stars/alex-karev/yunpao.svg?style=for-the-badge
[stars-url]: https://github.com/alex-karev/yunpao/stargazers
[issues-shield]: https://img.shields.io/github/issues/alex-karev/yunpao.svg?style=for-the-badge
[issues-url]: https://github.com/alex-karev/yunpao/issues
[license-shield]: https://img.shields.io/github/license/alex-karev/yunpao.svg?style=for-the-badge
[license-url]: https://github.com/alex-karev/yunpao/blob/master/LICENSE
