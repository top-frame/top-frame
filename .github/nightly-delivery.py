"""Merge one opted-in, checked PR and dispatch an exact-commit prerelease."""

import json
import os
import plistlib
import re
import subprocess

REPO = os.environ["GITHUB_REPOSITORY"]
BASE = os.environ["DEFAULT_BRANCH"]
LABEL = "nightly-release"
BANISH = REPO == "macshed/banish"
CHECKS = ("ci.yml", "performance.yml") if BANISH else ("ci.yml", "platforms.yml", "macos.yml", "performance.yml")
ENDPOINT = f"repos/{REPO}"
MERGED_PR = "number,mergeCommit,headRefOid,isCrossRepository"
OPEN_PR = "number,headRefOid,baseRefName,isCrossRepository,isDraft,mergeStateStatus"
TRUSTED = {"OWNER", "MEMBER", "COLLABORATOR"}


def gh(*args):
    return subprocess.check_output(["gh", *args], text=True)


def api(path, *args):
    return json.loads(gh("api", f"{ENDPOINT}/{path}", *args))


def prs(state, fields):
    return json.loads(gh("pr", "list", "--repo", REPO, "--base", BASE, "--label", LABEL,
                         "--state", state, "--limit", "50", "--json", fields))


def say(message):
    print(message)
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
        summary.write(f"{message}\n\n")


def checks_pass(head, number):
    for workflow in CHECKS:
        runs = api(f"actions/workflows/{workflow}/runs?event=pull_request&head_sha={head}&per_page=20")
        relevant = next((run for run in runs["workflow_runs"]
                         if any(item["number"] == number for item in run["pull_requests"])), None)
        if not relevant and workflow == "macos.yml":
            # This workflow is path-filtered. Require it whenever its filters match.
            files = json.loads(gh("api", "--paginate", "--slurp", f"{ENDPOINT}/pulls/{number}/files"))
            if not any(file["filename"].startswith(("src-tauri/", "plugins/"))
                       or file["filename"] in {
                           "scripts/plugin-lint.sh", "scripts/make-actions.sh",
                           "scripts/test-actions.sh", ".github/workflows/macos.yml",
                       } for page in files for file in page):
                continue
        if not relevant or relevant["conclusion"] != "success":
            say(f"PR #{number} is waiting for successful {workflow} on its current commit.")
            return False
    return True


def eligible(pr, base_sha):
    number, head = pr["number"], pr["headRefOid"]
    if pr["isCrossRepository"] or pr["isDraft"] or pr["mergeStateStatus"] != "CLEAN":
        say(f"PR #{number} is waiting for a clean, ready same-repo branch.")
        return False
    if api(f"compare/{base_sha}...{head}")["status"] != "ahead":
        say(f"PR #{number} needs to be updated to the current default branch.")
        return False
    pages = json.loads(gh("api", "--paginate", "--slurp", f"{ENDPOINT}/pulls/{number}/reviews"))
    latest = {review["user"]["login"]: review for page in pages for review in page
              if review.get("user") and review["state"] in {"APPROVED", "CHANGES_REQUESTED", "DISMISSED"}
              and review["author_association"] in TRUSTED and review["user"]["type"] == "User"}
    if any(review["state"] == "CHANGES_REQUESTED" for review in latest.values()):
        say(f"PR #{number} has requested changes.")
        return False
    if not any(review["state"] == "APPROVED" and review["commit_id"] == head for review in latest.values()):
        say(f"PR #{number} needs a collaborator approval on the current commit.")
        return False
    return checks_pass(head, number)


def version_at(commit):
    if BANISH:
        version = gh("api", f"{ENDPOINT}/contents/Resources/Info.plist?ref={commit}",
                     "-H", "Accept: application/vnd.github.raw+json")
        version = plistlib.loads(version.encode())["CFBundleShortVersionString"]
    else:
        raw = gh("api", f"{ENDPOINT}/contents/src-tauri/tauri.conf.json?ref={commit}",
                 "-H", "Accept: application/vnd.github.raw+json")
        version = json.loads(raw)["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("Expected a three-component app version.")
    return version


def tag_for(commit, number):
    return f"v{version_at(commit)}-nightly.{number}"


def publish(commit, number):
    path = f"contents/.github/workflows/nightly-maintenance.yml?ref={commit}"
    subprocess.run(["gh", "api", f"{ENDPOINT}/{path}", "--silent"], check=True)
    tag = tag_for(commit, number)
    matching = api(f"git/matching-refs/tags/{tag}")
    exact = next((ref for ref in matching if ref["ref"] == f"refs/tags/{tag}"), None)
    if exact and exact["object"]["sha"] != commit:
        raise RuntimeError(f"{tag} points to an unexpected commit.")
    if not exact:
        api("git/refs", "--method", "POST", "-f", f"ref=refs/tags/{tag}", "-f", f"sha={commit}")
    runs = api(
        f"actions/workflows/release.yml/runs?event=workflow_dispatch&branch={tag}&head_sha={commit}"
    )["workflow_runs"]
    if runs and (runs[0]["status"] != "completed" or runs[0]["conclusion"] == "success"):
        say(f"PR #{number} release run {runs[0]['html_url']} · {runs[0]['conclusion'] or runs[0]['status']}")
        return
    # REST dispatch is deliberate. Push events created by GITHUB_TOKEN do not run workflows.
    fields = [] if BANISH else ["-f", f"prerelease=nightly.{number}"]
    gh("workflow", "run", "release.yml", "--repo", REPO, "--ref", tag, *fields)
    say(f"Dispatched prerelease {tag} for PR #{number} at `{commit}`.")


def main():
    # Retry delivery of the newest opted-in merged PR if its build failed
    # or the workflow stopped between merging and dispatch.
    for pr in prs("merged", MERGED_PR):
        if pr["isCrossRepository"] or not pr["mergeCommit"]:
            continue
        commit = pr["mergeCommit"]["oid"]
        tag = tag_for(commit, pr["number"])
        runs = api(f"actions/workflows/release.yml/runs?event=workflow_dispatch&branch={tag}&head_sha={commit}")
        if not runs["workflow_runs"] or runs["workflow_runs"][0]["conclusion"] != "success":
            if not checks_pass(pr["headRefOid"], pr["number"]):
                continue
            publish(commit, pr["number"])
            return
        break
    base_sha = api(f"branches/{BASE}")["commit"]["sha"]
    for pr in sorted(prs("open", OPEN_PR), key=lambda item: item["number"]):
        if not eligible(pr, base_sha):
            continue
        number, head = pr["number"], pr["headRefOid"]
        version_at(head)
        if api(f"branches/{BASE}")["commit"]["sha"] != base_sha:
            say("Default branch advanced during verification. Delivery deferred.")
            return
        result = api(f"pulls/{number}/merge", "--method", "PUT", "-f", f"sha={head}", "-f", "merge_method=merge")
        if not result["merged"]:
            raise RuntimeError(f"GitHub declined merge of PR #{number}.")
        merged = result["sha"]
        parents = [parent["sha"] for parent in api(f"git/commits/{merged}")["parents"]]
        if parents != [base_sha, head]:
            raise RuntimeError(f"PR #{number} merged into a different base. Release requires verification.")
        say(f"Merged PR #{number} after approval and CI.")
        publish(merged, number)
        return
    say(f"No eligible PR labeled `{LABEL}`.")


if __name__ == "__main__":
    main()
