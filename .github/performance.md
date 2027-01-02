# Nightly regression checks

GitHub Actions runs at 08:00 UTC, fixed 1 AM MST. A 08:17 UTC retry skips itself when the day's scheduled run already succeeded. The functional suites and performance checks must pass before nightly delivery considers an approved `nightly-release` PR. Performance CI measures the candidate against its base on the same runner. Nightly uses the last successful default-branch run with measurements for that probe. The first parent is the initial baseline. If application inputs match, nightly records one new sample. Same-repository workflow-only PRs skip rebuilding equivalent application inputs.

Executable text and compressed UI bytes are exact comparisons. Runtime budgets allow runner variability and report positive changes below that tolerance. A larger increase needs a change-specific explanation in `.github/performance-rationale.json`, reviewed with the rest of the PR. For example:

```json
{
  "app_text_bytes": {
    "max_increase": 4096,
    "reason": "Adds the profile migration needed to preserve saved preferences during upgrades."
  }
}
```

The entry must differ from the comparison commit. `max_increase` is a maximum delta in the metric's own units. The report records the observed delta. An unchanged prior rationale cannot waive a later increase.

The `regression-*` artifacts contain values for both commits and the assessment. The `nightly-audit` artifact includes measured CI and performance evidence even when every free model is unavailable. Model availability does not prevent the measured review. Delivery still requires successful functional and performance checks and approval on the PR's current commit. A successful model review can attach findings and `cleanup.patch`, a small reduction that applies cleanly to the audited commit. Apply the patch on its own PR to run feature and performance checks.

The benchmark records release executable text bytes, the isolated macOS tray’s physical footprint, compressed dashboard assets, and scroll-frame cadence in headless Chromium. Three scroll trials report median p95 frame interval and the median share of slow frames. Chromium cadence measures the dashboard fixture. Actual macOS WebKit display frame drops require native capture.
