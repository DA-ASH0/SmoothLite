"""Local build and release commands for SmoothLite. Python 3.11+, Windows x64."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
REPO = "DA-ASH0/SmoothLite"
ORIGIN = f"https://github.com/{REPO}.git"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text("utf8"))["workspace"]["package"]["version"]
TAG = "v" + VERSION
EXE = "SmoothLite.exe"
ARCHIVE = f"SmoothLite-{TAG}.zip"
VIEWS = ("locked-bar", "edit-bar", "edit-style", "settings-look", "settings-widgets",
         "settings-behaviour", "settings-about", "start", "lite-tray", "lite-clock")
# Avoid syncing the Rust cache through a cloud-backed working directory.
CACHE = Path.home() / "AppData" / "Local" / "Temp" / "SmoothLite-build" / hashlib.sha256(
    str(ROOT).encode()).hexdigest()[:12]


def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def run(*args, stream=False, timeout=60, env=None):
    result = subprocess.run(args, cwd=ROOT, check=True, timeout=timeout, env=env,
                            stdout=None if stream else subprocess.PIPE)
    return "" if stream else result.stdout.decode("utf8").strip()


def git(*args):
    return run("git", *args)


def api(path):
    return json.loads(run("gh", "api", "--hostname", "github.com", f"repos/{REPO}/{path}"))


def verify_repo():
    require(git("remote", "get-url", "--all", "origin") == ORIGIN and
            git("remote", "get-url", "--push", "--all", "origin") == ORIGIN,
            "Expected the SmoothLite fork on origin for both fetch and push.")
    require(re.fullmatch(r"\d+\.\d+\.\d+", VERSION), "Use a numeric release version.")
    print(f"SmoothLite {TAG} | {git('rev-parse', '--short', 'HEAD')}")
    print(git("status", "--short", "--branch"))
    print(f"Build cache: {CACHE}")


def remote_git(*args):
    # Use the same GitHub CLI identity for Git and releases. No stored token or global changes.
    return git("-c", "credential.helper=", "-c", "credential.helper=!gh auth git-credential",
               "-c", "push.followTags=false", *args)


def online_check():
    account = run("gh", "api", "--hostname", "github.com", "user", "--jq", ".login")
    require(account.lower() == REPO.split("/")[0].lower(), "Select the fork owner's GitHub CLI account.")
    info = json.loads(run("gh", "api", "--hostname", "github.com", f"repos/{REPO}"))
    require(info["full_name"] == REPO and info["permissions"]["push"], "Missing push permission.")
    ref = remote_git("ls-remote", "--exit-code", "origin", "refs/heads/main").split()[0]
    print(f"GitHub account and origin verified. Remote main: {ref}")
    print(remote_git("push", "--dry-run", "origin", "HEAD:refs/heads/main"))
    actions = api("actions/permissions")
    require(actions["enabled"] is False,
            "GitHub Actions is enabled. Review the inherited push workflows before publishing.")
    print("Push dry run passed. GitHub Actions disabled. No changes sent.")
    return ref


def cargo(*args):
    scratch = CACHE / "temp"
    scratch.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, TEMP=str(scratch), TMP=str(scratch), CARGO_TARGET_DIR=str(CACHE))
    home = str(Path.home())
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(
        "--remap-path-prefix=" + p + "=build" for p in (home, home.replace("\\", "/")))
    # The invalid-update test reaches the config backup before rejecting its fake executable.
    with tempfile.TemporaryDirectory(dir=scratch, prefix="smooth-home-") as data:
        env["SMOOTH_HOME"] = data
        run("cargo", *args, "--locked", "--offline", stream=True, timeout=3600, env=env)


def test():
    cargo("test", "--workspace", "--profile", "fast")


def render(executable, dest):
    dest.mkdir(parents=True, exist_ok=True)
    for view in VIEWS:
        image = dest / f"{view}.png"
        run(executable, "--render", view, image, "lite")
        require(image.read_bytes().startswith(b"\x89PNG\r\n\x1a\n"), f"Invalid preview for {view}")
    print(f"Previews: {dest}")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def inspect_bytes(name, data):
    flat = data.replace(b"\0", b"").lower()
    profile = str(Path.home()).replace("\\", "/").lower().encode()
    require(profile not in flat.replace(b"\\", b"/"), f"User profile path in {name}")
    require(not re.search(rb"gh[pousr]_[\w]{30}|github_pat_[\w]{20}|sk-[\w-]{25,}|"
                          rb"akia[a-z0-9]{16}|-----begin [\w ]*private key", flat),
            f"Review possible credential in {name}")


def clean_head():
    require(not git("status", "--porcelain"), "Commit or set aside outstanding changes first.")
    return git("rev-parse", "HEAD")


def package():
    head = clean_head()
    test()
    cargo("build", "--release")
    binary = CACHE / "release" / "smooth.exe"
    require(run(binary, "--version").endswith(" " + VERSION), "Binary version mismatch.")
    out = ROOT / "out" / f"{TAG}-{head[:12]}"
    out.mkdir(parents=True, exist_ok=True)
    render(binary, out / "Previews")
    require(clean_head() == head, "Source changed during build.")
    content = binary.read_bytes()
    items = {EXE: content, "READ-ME.txt": (ROOT / "README.md").read_bytes(),
             "SHA256.txt": f"{sha(content)}  {EXE}\n".encode()}
    for name, flag in (("Install", "--install"), ("Restore-Windows-Taskbar", "--restore")):
        items[name + ".cmd"] = ('@echo off\r\nsetlocal\r\nset "SMOOTH_HOME="\r\n'
                                f'"%~dp0{EXE}" {flag}\r\nif errorlevel 1 pause\r\n').encode()
    for view in VIEWS:
        name = f"Previews/{view}.png"
        items[name] = (out / name).read_bytes()
    # Read only files tracked by the exact build commit. Never zip the working directory.
    for name in git("ls-tree", "-r", "--name-only", head, "--",
                    "crates", "Cargo.toml", "Cargo.lock", "rustfmt.toml", "LICENSE", "README.md").splitlines():
        items["Source/" + name] = subprocess.check_output(["git", "show", f"{head}:{name}"], cwd=ROOT)
    for name, data in items.items():
        inspect_bytes(name, data)
    (out / EXE).write_bytes(content)
    with zipfile.ZipFile(out / ARCHIVE, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in items.items():
            z.writestr(name, data)
    with zipfile.ZipFile(out / ARCHIVE) as z:
        require(z.testzip() is None and z.read(EXE) == content, "ZIP verification failed.")
    sums = {n: sha((out / n).read_bytes()) for n in (EXE, ARCHIVE)}
    (out / "build.json").write_text(json.dumps({"commit": head, "sha256": sums}, indent=2), "utf8")
    print(f"Local package verified: {out}")


def verify_assets(release, sums):
    assets = release["assets"]
    require(len(assets) == 2 and {a["name"]: a.get("digest") for a in assets} ==
            {n: "sha256:" + digest for n, digest in sums.items()}, "Release checksums differ.")
    require(all(a["state"] == "uploaded" and a["size"] > 0 for a in assets),
            "GitHub has not finished processing release assets.")


def check_unused_version():
    require(not remote_git("ls-remote", "--tags", "origin", "refs/tags/" + TAG), "Tag already exists.")
    # A previous interrupted upload can leave a draft without a Git tag.
    page = 1
    while True:
        releases = api(f"releases?per_page=100&page={page}")
        require(all(r["tag_name"] != TAG for r in releases), "Release or draft already exists.")
        if len(releases) < 100:
            return
        page += 1


def publish(notes, confirmed):
    require(confirmed == TAG, f"Specify --confirm {TAG} only after release approval.")
    require(git("branch", "--show-current") == "main", "Publish from main.")
    head = clean_head()
    out = ROOT / "out" / f"{TAG}-{head[:12]}"
    manifest = json.loads((out / "build.json").read_text("utf8"))
    sums = {n: sha((out / n).read_bytes()) for n in (EXE, ARCHIVE)}
    require(manifest == {"commit": head, "sha256": sums}, "Rebuild and review this exact commit.")
    body = notes.read_bytes()
    require(body.strip(), "Supply release notes.")
    inspect_bytes("release notes", body)
    remote = online_check()
    latest = api("releases/latest")
    require(tuple(map(int, VERSION.split("."))) >
            tuple(map(int, latest["tag_name"].removeprefix("v").split("."))),
            "Version is already released or older than Latest.")
    check_unused_version()
    require(clean_head() == head, "HEAD changed during checks.")
    if remote != head:
        git("merge-base", "--is-ancestor", remote, head)
        remote_git("push", "origin", f"{head}:refs/heads/main")
    require(api("commits/main")["sha"] == head, "Unexpected remote commit.")
    gh = ("gh", "release")
    repo = ("--repo", "github.com/" + REPO)
    run(*gh, "create", TAG, *repo, "--target", head, "--draft", "--title",
        f"SmoothLite {VERSION}", "--notes-file", notes, out / EXE, out / ARCHIVE, timeout=600)
    draft = json.loads(run(*gh, "view", TAG, *repo, "--json", "databaseId,isDraft,targetCommitish"))
    require(draft["isDraft"] and draft["targetCommitish"] == head, "Review the draft manually.")
    uploaded = api(f"releases/{draft['databaseId']}")
    require(uploaded["draft"] and not uploaded["prerelease"] and uploaded["tag_name"] == TAG
            and uploaded["target_commitish"] == head, "Unexpected draft metadata.")
    verify_assets(uploaded, sums)
    require(not remote_git("ls-remote", "--tags", "origin", "refs/tags/" + TAG),
            "Tag appeared during upload. Inspect the draft.")
    run(*gh, "edit", TAG, *repo, "--draft=false", "--latest")
    live = api("releases/latest")
    require(live["id"] == draft["databaseId"] and live["tag_name"] == TAG and
            not live["draft"] and not live["prerelease"], "Verify the Latest release.")
    require(api(f"commits/{TAG}")["sha"] == head, "Published tag points at a different commit.")
    verify_assets(live, sums)
    print(live["html_url"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["doctor", "check", "test", "preview", "package", "publish"])
    parser.add_argument("--notes", type=Path)
    parser.add_argument("--confirm")
    args = parser.parse_args()
    os.environ.update(GIT_TERMINAL_PROMPT="0", GCM_INTERACTIVE="Never",
                      GH_PROMPT_DISABLED="1", GH_NO_UPDATE_NOTIFIER="1")
    verify_repo()
    if args.command == "doctor":
        for tool in ("git", "gh", "cargo", "rustc"):
            require(shutil.which(tool), f"Missing {tool}")
            print(run(tool, "--version").splitlines()[0])
        run("git", "fsck", "--full", "--no-dangling")
        run("cargo", "metadata", "--offline", "--locked", "--format-version=1")
        print("Offline project checks passed.")
    elif args.command == "check":
        online_check()
    elif args.command == "test":
        test()
    elif args.command == "preview":
        cargo("build", "--profile", "fast")
        render(CACHE / "fast" / "smooth.exe", ROOT / "out" / "previews")
    elif args.command == "package":
        package()
    else:
        require(args.notes is not None, "Use --notes with a reviewed release notes file.")
        publish(args.notes.resolve(), args.confirm)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError, KeyError) as err:
        sys.exit(f"SmoothLite: {err}")
