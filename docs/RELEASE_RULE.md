# Releasing Compost

[简体中文](RELEASE_RULE_zh-CN.md)

1. Ensure any required fork versions are published. Preview the plan with `rust-script scripts/release-package.rs`. Releases follow Semantic Versioning and Conventional Commits; use `--major <package>` to request a major bump.
2. Add release notes at the top of each listed package's `CHANGELOG.md`. Use the planned `## [vX.Y.Z] - YYYY-MM-DD` heading and comparison link. Summarize user-visible changes and explain how to migrate breaking changes. If only dependencies changed, one line is enough.
3. Verify packages without publishing with `rust-script scripts/release-package.rs --check`. On a branch, run the script with `--prepare` and open a pull request titled `release: prepare workspace versions`. If `main` moves before merge, incorporate the new changes, update the notes, and rerun planning and preparation.
4. From a clean checkout of the latest `main`, run `rust-script scripts/release-package.rs --execute`. It verifies the packages and pushes one tag, `<package>-v<version>`, for each version that is not on crates.io yet.
5. Each tag starts the [release workflow](../.github/workflows/release.yml), which publishes that package to crates.io once the packages it depends on are there, and then creates the GitHub release from its changelog. A tag must name a commit of `main`. Push tags one by one, because GitHub starts no workflow when more than three arrive at once. To release a fork outside the workspace, such as `compost-winit`, push its tag by hand before the others.

The workflow publishes with the Actions secret `ISYCAT_CRATES_TOKEN`. If a run fails, run it again: a version that is already on crates.io is skipped.
