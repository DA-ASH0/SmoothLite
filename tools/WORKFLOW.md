# Local Windows workflow

Open the repository folder in the desktop app's Codex view and choose Local. Use Windows x64, Python 3.11+, Git, GitHub CLI, Rust MSVC, Visual Studio C++ Build Tools and the Windows SDK. Run commands from the repository root.

| Command | Effect |
| --- | --- |
| `python tools/smoothlite.py doctor` | Check local dependencies, Git integrity and origin offline. |
| `python tools/smoothlite.py check` | Verify the active GitHub identity, repository permissions, remote main, a dry-run push and Actions status. No remote changes. |
| `python tools/smoothlite.py test` | Run workspace tests locally. |
| `python tools/smoothlite.py preview` | Generate sample screenshots with the app renderer. |
| `python tools/smoothlite.py package` | Test, build, render and verify a local ZIP and standalone executable from a clean commit. |

If dependencies are missing, use `cargo fetch --locked` from an authorized environment with network access. The build cache stays under the current user's local Temp directory. Release outputs go to an ignored, versioned directory under out/. No global Git or CLI settings are changed.

## Network access

The CLI uses the active GitHub account and passes Git credentials through the GitHub CLI helper only for that command. If the network fails inside Codex, try the check in an ordinary PowerShell window in this project. A failure only inside Codex means its environment needs access. If the CLI reports a different active account, use `gh auth switch --hostname github.com --user DA-ASH0` after confirming the account is available. If sign-in is necessary, complete GitHub CLI authentication yourself. Never paste credentials into chat.

The fork inherited push-triggered workflows. The network check requires Actions to be disabled for the repository before publishing. If status cannot be verified, investigate before pushing. No workflow dispatch, remote build service or scheduled job is required.

## Publishing a reviewed update

1. Confirm the branch and working tree. Review any upstream changes. Use `git fetch origin` and inspect the difference before integrating. This project may start with shallow history. Fetch full history only if needed.
2. Update the numeric workspace version, Cargo.lock, installer caption and docs together. Check the diff, test, inspect previews and commit just the intended files locally on main.
3. Run the package command. Inspect the resulting ZIP, build.json, executable and preview images. Write release notes in an ignored file under out/. Confirm approval for that exact version.
4. Use `python tools/smoothlite.py publish --confirm vX.Y.Z --notes out/notes.md`, substituting the reviewed version. This is the only command here that changes GitHub. It checks the package and remote, pushes the exact commit without force, creates a draft, verifies both uploaded SHA-256 digests, publishes it and checks Latest. If a step fails, inspect the remote state before retrying. Never overwrite an existing release or tag.
5. Check the previous updater against the live response. Report publication separately from installation. The app updates only when the user requests it.
