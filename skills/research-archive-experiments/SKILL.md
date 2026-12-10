---
name: research-archive-experiments
description: 将一次科研实验的方案、指标、报告与日志冻结为可校验的本地归档，整理实验经验，并在用户需要时存入跨项目的 YunPao 个人记忆库。用于归档、复盘或检索已有实验。
---

# 实验归档与记忆

从项目根目录操作。先确定课题目录 `research/<topic>/` 和实验编号 `<run>`，按编号读取 `experiments/<run>/`。以该轮的 `idea.snapshot.json` 和 `experiment-plan.json` 解释指标，用 `report.md`、`metrics.json`、日志或原始输出定位结论的依据。

**运行中**：在实验目录写简短的 `memory.md` 草稿。写明问题、观察到的结果、证据的相对路径、适用条件，以及下一次值得保留或改变的做法。失败、中断或证据不足时记录最后完成的步骤和恢复办法。将指标中的实测值与推测分开。等运行结束后再冻结产物。

**归档已有实验**：运行 `yunpao archive save <topic> <run> --tag <标签>`。默认采用 `memory.md`，旧运行可用 `--lesson '经验和证据路径'` 指定摘要，或采用已有报告的开头。命令复制实验目录内的普通文件；先检查产物目录，只把本次希望保留的材料放入其中。重试同一编号会返回第一次保存的快照。

运行 `yunpao archive verify <topic> <run>` 核对文件，使用 `yunpao archive show <topic> <run>` 回查清单。交付课题、运行编号、实验状态、归档位置和仍缺少的证据。有计划修改时用新的运行编号记录新的实验。

**复用经验**：用 `yunpao archive list --query '关键词'` 查当前项目。用户要求长期保留这条经验时，执行 `yunpao memory promote <topic> <run>`，把摘要、标签和出处保存到个人库。通用经验可用 `yunpao memory add '标题' '经验' --tag <标签>` 单独记录。在其他项目执行 `yunpao memory list --query '关键词'`，取用前核对来源和适用条件。
