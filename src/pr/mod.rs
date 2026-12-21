//! Pull/merge request lookup through the `gh` and `glab` CLIs.
//!
//! No tokens are read or stored. When the CLI is missing, unauthenticated, or
//! the remote is unsupported, the lookup returns a reason instead of failing.

use std::{path::Path, process::Command};

use serde_json::Value;

use crate::{
    api::{PrLookup, PrStatus},
    git::Git,
    terminal::find_executable,
};

/// Looks up the PR/MR for `branch` in the repository at `cwd`.
pub fn lookup(git: &Git, cwd: &Path, remote: &str, branch: &str) -> PrLookup {
    let url = match git.text(cwd, &["remote", "get-url", remote]) {
        Ok(url) if !url.trim().is_empty() => url,
        _ => {
            return PrLookup {
                status: None,
                reason: Some(format!("remote `{remote}` is not configured")),
            };
        }
    };
    match provider(&url) {
        Some(Provider::GitHub) => lookup_github(cwd, branch),
        Some(Provider::GitLab) => lookup_gitlab(cwd, branch),
        None => PrLookup {
            status: None,
            reason: Some(format!("unsupported remote URL: {url}")),
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Provider {
    GitHub,
    GitLab,
}

fn provider(url: &str) -> Option<Provider> {
    let lower = url.to_ascii_lowercase();
    if lower.contains("github") {
        Some(Provider::GitHub)
    } else if lower.contains("gitlab") {
        Some(Provider::GitLab)
    } else {
        None
    }
}

fn lookup_github(cwd: &Path, branch: &str) -> PrLookup {
    let Some(gh) = find_executable("gh") else {
        return PrLookup {
            status: None,
            reason: Some("`gh` is not installed; install GitHub CLI to show PR status".into()),
        };
    };
    let output = Command::new(gh)
        .current_dir(cwd)
        .args([
            "pr",
            "list",
            "--head",
            branch,
            "--state",
            "all",
            "--limit",
            "1",
            "--json",
            "number,title,state,isDraft,url,statusCheckRollup,reviewDecision,mergeable,baseRefName,headRefName,updatedAt",
        ])
        .output();
    let output = match output {
        Ok(output) => output,
        Err(error) => {
            return PrLookup {
                status: None,
                reason: Some(format!("failed to run `gh`: {error}")),
            };
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return PrLookup {
            status: None,
            reason: Some(if stderr.is_empty() {
                "`gh` could not read pull requests; run `gh auth login`".into()
            } else {
                stderr
            }),
        };
    }
    let value: Value = match serde_json::from_slice(&output.stdout) {
        Ok(value) => value,
        Err(error) => {
            return PrLookup {
                status: None,
                reason: Some(format!("invalid `gh` output: {error}")),
            };
        }
    };
    let Some(pr) = value.as_array().and_then(|items| items.first()) else {
        return PrLookup {
            status: None,
            reason: Some("no pull request found for this branch".into()),
        };
    };
    PrLookup {
        status: Some(PrStatus {
            provider: "github".into(),
            number: pr.get("number").and_then(Value::as_u64).unwrap_or(0),
            title: string(pr, "title"),
            state: github_state(pr),
            url: string(pr, "url"),
            checks: github_checks(pr.get("statusCheckRollup")),
            review: github_review(pr.get("reviewDecision").and_then(Value::as_str)),
            mergeable: pr
                .get("mergeable")
                .and_then(Value::as_str)
                .map(|value| value.to_ascii_lowercase()),
            base_ref: optional_string(pr, "baseRefName"),
            head_ref: optional_string(pr, "headRefName"),
            updated_at: iso_timestamp(pr.get("updatedAt").and_then(Value::as_str)),
        }),
        reason: None,
    }
}

fn lookup_gitlab(cwd: &Path, branch: &str) -> PrLookup {
    let Some(glab) = find_executable("glab") else {
        return PrLookup {
            status: None,
            reason: Some("`glab` is not installed; install GitLab CLI to show MR status".into()),
        };
    };
    let mut output = Command::new(&glab)
        .current_dir(cwd)
        .args([
            "mr",
            "list",
            "--source-branch",
            branch,
            "--all",
            "--per-page",
            "1",
            "--output",
            "json",
        ])
        .output();
    if let Ok(ref result) = output
        && !result.status.success()
    {
        output = Command::new(&glab)
            .current_dir(cwd)
            .args([
                "mr",
                "list",
                "--source-branch",
                branch,
                "--per-page",
                "1",
                "--output",
                "json",
            ])
            .output();
    }
    let output = match output {
        Ok(output) => output,
        Err(error) => {
            return PrLookup {
                status: None,
                reason: Some(format!("failed to run `glab`: {error}")),
            };
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return PrLookup {
            status: None,
            reason: Some(if stderr.is_empty() {
                "`glab` could not read merge requests; run `glab auth login`".into()
            } else {
                stderr
            }),
        };
    }
    let value: Value = match serde_json::from_slice(&output.stdout) {
        Ok(value) => value,
        Err(error) => {
            return PrLookup {
                status: None,
                reason: Some(format!("invalid `glab` output: {error}")),
            };
        }
    };
    let Some(mr) = value.as_array().and_then(|items| items.first()) else {
        return PrLookup {
            status: None,
            reason: Some("no merge request found for this branch".into()),
        };
    };
    PrLookup {
        status: Some(PrStatus {
            provider: "gitlab".into(),
            number: mr.get("iid").and_then(Value::as_u64).unwrap_or(0),
            title: string(mr, "title"),
            state: string(mr, "state").to_ascii_lowercase(),
            url: string(mr, "web_url"),
            checks: gitlab_checks(mr),
            review: gitlab_review(mr),
            mergeable: mr
                .get("detailed_merge_status")
                .or_else(|| mr.get("merge_status"))
                .and_then(Value::as_str)
                .map(|value| value.to_ascii_lowercase()),
            base_ref: optional_string(mr, "target_branch"),
            head_ref: optional_string(mr, "source_branch"),
            updated_at: iso_timestamp(mr.get("updated_at").and_then(Value::as_str)),
        }),
        reason: None,
    }
}

fn optional_string(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// Parses an RFC 3339 timestamp into Unix seconds without pulling in a date
/// library. Only the `YYYY-MM-DDTHH:MM:SS` prefix is required.
fn iso_timestamp(text: Option<&str>) -> Option<u64> {
    let text = text?;
    let bytes = text.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    let number =
        |start: usize, end: usize| -> Option<i64> { text.get(start..end)?.parse::<i64>().ok() };
    let year = number(0, 4)?;
    let month = number(5, 7)?;
    let day = number(8, 10)?;
    let hour = number(11, 13)?;
    let minute = number(14, 16)?;
    let second = number(17, 19)?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second;
    u64::try_from(seconds).ok()
}

/// Days since 1970-01-01 for a proleptic Gregorian date (Howard Hinnant).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let adjusted_month = (month + 9) % 12;
    let day_of_year = (153 * adjusted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn string(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn github_state(pr: &Value) -> String {
    let state = string(pr, "state").to_ascii_lowercase();
    let draft = pr.get("isDraft").and_then(Value::as_bool).unwrap_or(false);
    if draft && state == "open" {
        "draft".into()
    } else {
        state
    }
}

fn github_checks(value: Option<&Value>) -> Option<String> {
    let checks = value?.as_array()?;
    if checks.is_empty() {
        return None;
    }
    let mut pending = false;
    for check in checks {
        let status = check
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_ascii_uppercase();
        let conclusion = check
            .get("conclusion")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_ascii_uppercase();
        if matches!(
            conclusion.as_str(),
            "FAILURE" | "CANCELLED" | "TIMED_OUT" | "ACTION_REQUIRED" | "STARTUP_FAILURE"
        ) {
            return Some("failing".into());
        }
        if matches!(
            status.as_str(),
            "QUEUED" | "IN_PROGRESS" | "PENDING" | "WAITING" | "REQUESTED"
        ) || conclusion.is_empty()
        {
            pending = true;
        }
    }
    Some(if pending { "pending" } else { "passing" }.into())
}

fn github_review(value: Option<&str>) -> Option<String> {
    match value?.to_ascii_uppercase().as_str() {
        "APPROVED" => Some("approved".into()),
        "CHANGES_REQUESTED" => Some("changes_requested".into()),
        "REVIEW_REQUIRED" => Some("pending".into()),
        _ => None,
    }
}

fn gitlab_checks(mr: &Value) -> Option<String> {
    let status = mr
        .get("head_pipeline")
        .and_then(|pipeline| pipeline.get("status"))
        .and_then(Value::as_str)?
        .to_ascii_lowercase();
    Some(
        match status.as_str() {
            "success" => "passing",
            "failed" | "canceled" => "failing",
            "running" | "pending" | "created" | "waiting_for_resource" | "preparing" => "pending",
            _ => "unknown",
        }
        .into(),
    )
}

fn gitlab_review(mr: &Value) -> Option<String> {
    match mr.get("approved").and_then(Value::as_bool) {
        Some(true) => Some("approved".into()),
        Some(false) => Some("pending".into()),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_providers() {
        assert_eq!(
            provider("git@github.com:owner/repo.git"),
            Some(Provider::GitHub)
        );
        assert_eq!(
            provider("https://gitlab.com/owner/repo.git"),
            Some(Provider::GitLab)
        );
        assert_eq!(provider("https://example.com/owner/repo.git"), None);
    }

    #[test]
    fn maps_github_states_and_checks() {
        let pr = serde_json::json!({
            "state": "OPEN",
            "isDraft": true,
            "statusCheckRollup": [
                {"status": "COMPLETED", "conclusion": "SUCCESS"},
                {"status": "IN_PROGRESS", "conclusion": null}
            ],
            "reviewDecision": "APPROVED"
        });
        assert_eq!(github_state(&pr), "draft");
        assert_eq!(
            github_checks(pr.get("statusCheckRollup")).as_deref(),
            Some("pending")
        );
        assert_eq!(
            github_review(pr.get("reviewDecision").and_then(Value::as_str)).as_deref(),
            Some("approved")
        );
    }

    #[test]
    fn maps_gitlab_pipeline_status() {
        let mr = serde_json::json!({
            "head_pipeline": {"status": "failed"},
            "approved": true
        });
        assert_eq!(gitlab_checks(&mr).as_deref(), Some("failing"));
        assert_eq!(gitlab_review(&mr).as_deref(), Some("approved"));
    }
}
