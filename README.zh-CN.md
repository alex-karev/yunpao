<p align="center">
  <a href="https://github.com/alex-karev/yunpao"><img src="assets/logo.png" alt="云跑标志" width="100" height="100"></a>
</p>

<h1 align="center">云跑 YunPao</h1>

[![发布版本][release-badge]][releases] [![贡献者][contributors-badge]][contributors] [![派生仓库][forks-badge]][forks] [![星标][stars-badge]][stars] [![问题][issues-badge]][issues] [![许可证][license-badge]](LICENSE)

[English](README.md) | 简体中文 | [Русский](README.ru.md)

云跑是一个面向 AI 辅助科研和远程任务的开源工作台。你可以查阅论文、提出可验证的研究想法，在本机或通过 SSH 运行实验，并集中保存实验依据。

[官方网站（英文）](https://alex-karev.github.io/yunpao/) · [下载云跑][releases] · [报告错误](https://github.com/alex-karev/yunpao/issues/new?labels=bug) · [建议新功能](https://github.com/alex-karev/yunpao/issues/new?labels=enhancement)

![云跑工作台演示（中文字幕）](assets/ui-demo.zh.gif)

## 功能

- **分阶段开展研究。** 收集带来源链接的论文，对比研究方法与想法，选定实验方案，审阅每个阶段的产出后再继续。
- **按阶段选择智能体。** 调用本机安装的 Codex、Claude Code、Gemini CLI 或 Pi，各自使用已有账户和额度。重新运行前可以补充反馈。
- **实验结果可追溯。** 按运行记录保存报告、方案、指标和日志，归档时记录文件校验和，并把经验存为可复用的个人笔记。
- **SSH 后台任务。** 同步项目文件，断开连接后任务仍会运行。随时重新连接查看实时日志，只下载需要的产物。
- **服务器与会话管理。** 管理多台 Linux 服务器和项目会话，监控 NVIDIA GPU，安排任务队列，并打开 SSH 终端。
- **桌面端、浏览器和终端。** 桌面应用和本地网页支持简体中文、英语及俄语。也可使用 Rust CLI 和终端界面，或通过 [VS Code 扩展](vscode-extension/)管理会话和任务。
- **脚本化配置。** 按项目设置可重复运行的操作、环境和产物路径，供脚本或智能体调用。

## 安装

从 [GitHub Releases](https://github.com/alex-karev/yunpao/releases) 下载 Windows x64、Intel macOS 或 Linux x64 版本。解压后运行程序。Linux 也可以直接安装软件包：

```sh
# Debian 或 Ubuntu
sudo apt install ./yunpao_*.deb

# Arch Linux
sudo pacman -U ./yunpao-*.pkg.tar.zst
```

Linux 软件包会将云跑添加到应用菜单。桌面窗口在 Linux 上使用 WebKitGTK 4.1，在 Windows 上使用 WebView2。若要从源码构建，请安装 [Rust 工具链](https://rust-lang.org/tools/install/)和桌面构建依赖（Debian 或 Ubuntu 上为 `libwebkit2gtk-4.1-dev`），然后在仓库目录中运行 `cargo install --path . --locked`。如需自行打包 `.deb`，安装 `cargo-deb` 后运行 `cargo deb`。生成的软件包也包含启动项和图标。

请在本机安装并登录至少一个受支持的智能体：Codex、Claude Code、Gemini CLI 或 Pi。云跑使用各智能体自己的登录状态和配额。如需运行远程实验，本机的 `PATH` 中需有 OpenSSH 和 `rsync`，远程 Linux 服务器需能通过 SSH 访问并安装 `rsync`。

## 开展研究

1. 从应用菜单打开云跑，或运行不带参数的 `yunpao`，即可打开桌面窗口。如需使用浏览器，运行 `yunpao ui` 后打开 [localhost:8080](http://localhost:8080)。从包含 `yunpao.toml` 的目录启动时，云跑使用当前项目；否则使用独立的本地工作区。若想在指定目录创建项目，请先在该目录运行 `yunpao init`。
2. 打开 **研究**，创建课题，并为每个阶段选定智能体。文献综述、构思和实验可以分别使用不同的智能体。
3. **收集论文。** 审阅来源、方法比较和现有研究的空白，再继续下一步。
4. **形成想法。** 比较候选方案，选择要验证的想法，并确认实验计划与选择一致。
5. **运行实验。** 跟踪智能体的进度，查看报告、指标和日志。智能体运行结束不等于实验已完成，请检查报告状态和引用的证据。

每个课题在项目或工作区的 `research/` 下都有独立目录，用于保存论文目录、想法对比和各次实验的文件。需要远程运行时，打开 **服务器** 添加 SSH 主机、监控 NVIDIA GPU、提交任务、查看日志和下载结果。断开连接后，远程任务仍会继续运行。

## 保存证据

可从实验报告或运行记录归档一次实验，保存计划、结果、日志和文件校验和。打开 **档案与记忆** 查阅过去的实验、校验文件或将经验保存到个人记忆库。以后可以在其他项目中复用这些笔记，也可以将其加入下一轮修改想法时的反馈。

[研究技能](skills/)说明了各阶段需要产出的文件，也可以直接交给 AI 智能体使用。若要在终端或脚本中操作，请运行 `yunpao --help`。

## 语言

默认跟随系统语言，不支持的语言会回退到英语。打开 **语言设置**，可选简体中文、英语或俄语。设置对网页和以后运行的终端命令生效。也可运行 `yunpao edit --global`，在全局 `config.toml` 顶部设置 `language = "zh-CN"`，或改为 `"system"`、`"en"`、`"ru"`。部分控制台消息和研究内容尚未翻译。

## 许可证

[GPL-3.0](LICENSE) · [报告问题][issues]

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
