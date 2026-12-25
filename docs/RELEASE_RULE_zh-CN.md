# 发布 Compost

[English](RELEASE_RULE.md)

1. 确认所需的 fork 版本已发布。运行 `rust-script scripts/release-package.rs` 预览计划。发布遵循语义化版本与 Conventional Commits；用 `--major <package>` 指定主版本升级。
2. 在计划所列各包的 `CHANGELOG.md` 顶部添加发布说明。使用计划给出的 `## [vX.Y.Z] - YYYY-MM-DD` 标题和版本对比链接。概述用户可见的变化，并说明破坏性变更的迁移办法；仅更新依赖时，一行即可。
3. 运行 `rust-script scripts/release-package.rs --check` 验证而不发布。在分支上用 `--prepare` 运行脚本，并提交标题为 `release: prepare workspace versions` 的 pull request。若合并前 `main` 有新的改动，整合后更新说明并重新预览、准备发布。
4. 在最新 `main` 的干净检出中运行 `rust-script scripts/release-package.rs --execute`。它会验证各包，并为每个尚未发布到 crates.io 的版本推送一个标签 `<package>-v<version>`。
5. 每个标签都会启动[发布工作流](../.github/workflows/release.yml)：待所依赖的包都已在 crates.io 上后发布该包，再根据其更新日志创建 GitHub release。标签必须指向 `main` 上的提交。请逐个推送标签，因为一次推送超过三个标签时 GitHub 不会启动工作流。发布工作区之外的 fork（如 `compost-winit`）时，请先手动推送它的标签。

工作流使用 Actions secret `ISYCAT_CRATES_TOKEN` 发布。若运行失败，重新运行即可：已在 crates.io 上的版本会被跳过。
