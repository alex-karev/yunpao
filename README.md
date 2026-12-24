<p align="center">
  <a href="https://github.com/alex-karev/yunpao"><img src="assets/logo.png" alt="YunPao logo" width="100" height="100"></a>
</p>

<h1 align="center">YunPao</h1>

[![Release][release-badge]][releases] [![Contributors][contributors-badge]][contributors] [![Forks][forks-badge]][forks] [![Stars][stars-badge]][stars] [![Issues][issues-badge]][issues] [![License][license-badge]](LICENSE)

English | [简体中文](README.zh-CN.md) | [Русский](README.ru.md)

YunPao is an open-source workspace for AI-assisted research and remote jobs. Review papers, develop testable ideas, run experiments locally or over SSH, and keep the evidence together.

[Website](https://alex-karev.github.io/yunpao/) · [Download YunPao][releases] · [Report a bug](https://github.com/alex-karev/yunpao/issues/new?labels=bug) · [Request a feature](https://github.com/alex-karev/yunpao/issues/new?labels=enhancement)

![YunPao dashboard demo with English subtitles](assets/ui-demo.en.gif)

## Features

- **Guided research workflow.** Collect papers with source links, compare methods and ideas, select an experiment plan, and review each stage before moving on.
- **Choose an agent for each stage.** Use locally installed Codex, Claude Code, Gemini CLI, or Pi with its own account and quota. Send feedback before a rerun.
- **Traceable experiments.** Keep reports, plans, metrics, and logs by run. Archive results with file checksums and save lessons as reusable personal notes.
- **Background jobs over SSH.** Sync project files, run tasks that survive disconnects, reconnect to live logs, and download just the artifacts you need.
- **Server and session dashboard.** Manage multiple Linux servers and project sessions, monitor NVIDIA GPUs, queue jobs, and open SSH terminals.
- **Desktop, browser, and terminal.** Use the desktop app or local web dashboard in English, Simplified Chinese, or Russian. Use the Rust CLI or TUI from a terminal, or manage sessions and jobs from the [VS Code extension](vscode-extension/).
- **Scriptable configuration.** Define repeatable actions, environment settings, and artifact paths per project, then invoke them from scripts or agents.

## Install

Download YunPao from [GitHub Releases](https://github.com/alex-karev/yunpao/releases). Windows x64, Intel macOS, and Linux x64 builds are available. Extract the archive and launch the executable. On Linux you can also install a package:

```sh
# Debian or Ubuntu
sudo apt install ./yunpao_*.deb

# Arch Linux
sudo pacman -U ./yunpao-*.pkg.tar.zst
```

The Linux packages add YunPao to your application menu. The desktop window uses WebKitGTK 4.1 on Linux and WebView2 on Windows. To build from source, install the [Rust toolchain](https://rust-lang.org/tools/install/) and the desktop build dependencies (`libwebkit2gtk-4.1-dev` on Debian or Ubuntu), then run `cargo install --path . --locked` from the repository. To build your own `.deb`, run `cargo deb` with `cargo-deb` installed. The resulting package also includes the launcher and icon.

Install and sign in to at least one supported agent on your computer: Codex, Claude Code, Gemini CLI, or Pi. YunPao uses each agent's own login and quota. For remote experiments, the local machine needs OpenSSH and `rsync` on `PATH`, and the remote Linux server needs SSH access and `rsync`.

## Run a research project

1. Open YunPao from the app menu or run `yunpao` without arguments to launch the desktop window. For the browser instead, run `yunpao ui` and open [localhost:8080](http://localhost:8080). It uses a separate local workspace unless you launch it from a directory containing `yunpao.toml`. To create a project in a specific directory, run `yunpao init` there first.
2. Open **Research**, create a topic, and choose an agent for each stage. You can use different agents for literature review, idea development, and experiments.
3. **Collect papers.** Review the sources, method comparisons, and research gaps before moving on.
4. **Develop ideas.** Compare candidates and choose one to test. Check that the experiment plan matches your selection.
5. **Run experiments.** Follow the agent's progress, then read the report, metrics, and logs. A finished agent run is not proof that an experiment is complete. Check the report status and the evidence it cites.

Each topic has a directory under `research/` inside the project or workspace. It holds the paper catalog, idea comparison, and separate folders for experiment runs. For remote work, use **Servers** to add an SSH host, monitor NVIDIA GPUs, submit jobs, watch logs, and fetch results. Remote jobs keep running after you disconnect.

## Keep the evidence

Archive a run from its report or run record to keep a snapshot of its plan, results, logs, and file checksums. Use **Archives and notes** to find past experiments, verify files, or save a lesson to your personal notes. You can reuse those notes in other projects or add them to feedback for the next idea revision.

The [research skills](skills/) describe the outputs each stage expects. They can also be used directly with an AI agent. For terminal or scripted access, run `yunpao --help`.

## Language

YunPao follows the system language by default and falls back to English. Open **Language settings** to choose English, Simplified Chinese, or Russian. The preference applies to the dashboard and future terminal commands. You can also set `language = "system"`, `"en"`, `"zh-CN"`, or `"ru"` at the top of the global `config.toml` (`yunpao edit --global`). Some dashboard messages and research content are not translated.

## License

[GPL-3.0](LICENSE) · [Report an issue][issues]

[release-badge]: https://img.shields.io/github/v/release/alex-karev/yunpao?style=for-the-badge
[contributors-badge]: https://img.shields.io/github/contributors/alex-karev/yunpao?style=for-the-badge
[forks-badge]: https://img.shields.io/github/forks/alex-karev/yunpao?style=for-the-badge
[stars-badge]: https://img.shields.io/github/stars/alex-karev/yunpao?style=for-the-badge
[issues-badge]: https://img.shields.io/github/issues/alex-karev/yunpao?style=for-the-badge
[license-badge]: https://img.shields.io/github/license/alex-karev/yunpao?style=for-the-badge
[releases]: https://github.com/alex-karev/yunpao/releases
[contributors]: https://github.com/alex-karev/yunpao/graphs/contributors
[forks]: https://github.com/alex-karev/yunpao/network/members
[stars]: https://github.com/alex-karev/yunpao/stargazers
[issues]: https://github.com/alex-karev/yunpao/issues
