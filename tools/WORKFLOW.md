# Local Windows workflow

Open the repository folder in the desktop app's Codex view and choose Local. Use Windows x64, Python 3.11+, Git, GitHub CLI, Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. Run commands from the repository root.

| Command | Effect |
| --- | --- |
| `python tools/smoothlite.py doctor` | Check local dependencies, Git integrity and origin offline. |
| `python tools/smoothlite.py check` | Verify the active GitHub identity, repository permissions, remote main, a dry-run push and Actions status. No remote changes. |
| `python tools/smoothlite.py test` | Run workspace tests locally. |
| `python -B -m unittest discover -s tools` | Exercise offline workflow safeguards with mocked GitHub calls. |
| `python tools/smoothlite.py preview` | Generate sample screenshots with the app renderer. |
| `python tools/smoothlite.py package` | Test, build, render and verify a local ZIP and standalone executable from a clean commit. |

If dependencies are missing, use `cargo fetch --locked` from an authorized environment with network access. Cargo runs locked and offline with a disposable `SMOOTH_HOME`. Use the wrapper even for tests because the invalid-update case reaches config backup. Keep the three environment-dependent tests opt-in. Two interact with the real desktop.

Use the Temp cache printed by doctor for both profiles. The key depends on the checkout path. After a move, recompile workspace crates if cached binaries still reference the old manifest directory. Avoid a second target tree. Keep previews, logs, local notes and packages under ignored `out/`. Preserve previous output before rerunning a command for the same destination.

## Network access

Check the owner with `gh api user --jq .login`. Use the GitHub CLI keyring via the command-scoped helper below. Leave global credentials untouched. If sandbox networking fails, request access for the specific check. Distinguish network errors, CLI identity, repository permissions and connector access. A dry run is preliminary. Do not request tokens or use a browser for uploads.

Inherited CI watches main and pull requests. The upstream release job watches `v*` tags and can publish upstream assets. Keep repository Actions disabled. Stop before any push if this cannot be verified. Explain any proposed permission change and obtain approval first.

## Source changes

1. Review the request, inspect `git status -sb`, run doctor and check, then fetch and compare. In PowerShell, use the same credentials as the wrapper for each network operation.

   ```powershell
   $auth = @('-c', 'credential.helper=', '-c', 'credential.helper=!gh auth git-credential', '-c', 'push.followTags=false')
   git @auth fetch --no-tags origin main
   git log --left-right --oneline origin/main...HEAD
   ```

2. Resolve unexpected changes with the owner. Never reset, force-push or overwrite another contributor's work. Keep the scope of each commit explicit. Run both test suites. For UI work, open the rendered PNGs and compare relevant states. For an extra scale, invoke the cached fast binary with `--render settings-look out/look150.png lite scale=1.5`.
3. Check keyboard focus, contrast, scrolling, errors, empty states and reduced motion. Verify top/bottom edges and mixed DPI when desktop testing is authorized. Report any gaps. Use sample data only. Do not operate the installed taskbar, restart processes or alter startup during routine checks.
4. Review the staged diff, `git diff --cached --check`, no-reply identity, paths, credentials and notices. Commit only approved changes. Review `git log origin/main..HEAD` and the outgoing diff. Re-run check immediately before pushing. On the owner PC, approved, tested changes go to main automatically when the repository and remote match expectations.
5. From a clean main, use `git @auth push origin HEAD:refs/heads/main` in the same shell. Verify the SHA with `git @auth ls-remote origin refs/heads/main`. Confirm Actions remains disabled. Source synchronization leaves the installed version and Latest unchanged.

## Publishing a reviewed update

1. Follow the source checks. Fetch additional history only if required. Confirm a release request for a new numeric version. Check existing drafts and tags before preparing assets.
2. Update the numeric workspace version, Cargo.lock, installer caption and docs together. Check the diff, test, inspect previews and commit just the intended files locally on main.
3. Run package from the clean commit. Verify `out/vX.Y.Z-<short SHA>/build.json`, standalone `SmoothLite.exe` and ZIP. Inspect the install and restore scripts, tracked source, licences, checksums and sample previews. Scan binaries, filenames and notes for private information. Confirm the previous updater accepts a sample response and the executable says exactly `SmoothLite X.Y.Z`. Write notes under `out/` describing changes, limitations and unsigned status.
4. With approval for the exact release, run `python tools/smoothlite.py publish --confirm vX.Y.Z --notes out/notes.md`. This can push main, create a draft, upload both assets and publish it as Latest. It rejects existing versions, tags and matching drafts, verifies both SHA-256 digests before and after publication and checks the live tag commit. If any step fails, inspect main, tags, drafts and Latest before retrying. A failure after publication can leave a live release. Never replace or delete it silently.
5. Read `gh api repos/DA-ASH0/SmoothLite/releases/latest` through the previous version's `smooth_core::release::read`. Confirm it offers the expected newer stable version, fork URLs, byte count and hash. Record remaining live checks separately. The user controls installation through **System → About and updates → Check for updates**. Publishing never authorizes installation or restart. See [handover limitations](../docs/DESIGN.md#handover-and-failure-cases).
