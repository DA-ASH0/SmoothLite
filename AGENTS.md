# SmoothLite project

This is the Windows 11 x64 desktop taskbar fork at DA-ASH0/SmoothLite. Read [README](README.md), [design and feature status](docs/DESIGN.md) and [local workflow](tools/WORKFLOW.md). Check Git status and branch history before editing. Preserve shallow history, unpublished commits and other local work.

## Working here

- Use local Git, Cargo and GitHub CLI. Work from this repository root. No browser uploads, hosted builds, global credential changes or stored access tokens. If network access fails, report which check failed. Do not switch to Chrome.
- Start with `python tools/smoothlite.py doctor`. Use `python tools/smoothlite.py check` for the network and push dry run. The latter must not publish. If the branch is behind, inspect the remote changes and use a fast-forward only where appropriate. Never force-push.
- Build with locked dependencies. `python tools/smoothlite.py test` runs offline workspace tests. `python tools/smoothlite.py preview` renders sample screens to out/previews without replacing the desktop. Run `python -B -m unittest discover -s tools` after workflow changes.
- Do not stop or restart any process, including SmoothLite or Explorer, without explicit approval. Testing a new build must not launch a second taskbar or change a user's settings. Keep the existing app and its config separate from this repository.
- Keep output under ignored out/ or the local build cache. Review diffs for personal data, secrets, absolute paths and local configuration before committing. Use a GitHub no-reply address. Never include a user's real screenshots in a public release.
- Inspect the existing behaviour and adjacent risks first. Agree on product scope before substantial changes. Implement locally, run the relevant checks, inspect sample renders and report what still needs a real desktop. Update the design notes when behaviour or priorities change.
- Never install, uninstall, change startup, run a second shell (including `--try`), or change repository visibility, fork status or permissions without explicit approval. Keep Actions disabled. No runner, additional service or paid infrastructure. Preserve copyright, GPL and component notices.

## Interaction design

- Preserve compact floating pills, dark glass, rounded corners, subtle edges, clear type and restrained motion. For a substantial redesign, compare two or three distinct directions with trade-offs and a recommendation before implementing. Label concepts separately from app renders.
- Keep the taskbar locked by default. Allow everyday actions while locked. Put edits behind Unlock taskbar. Use the same four groups in Settings and on the taskbar. Appearance covers visual style and animation. Functionality covers behaviour, positioning and shortcuts. Features covers widgets and tray controls. System covers general preferences, privacy and updates.
- Check keyboard navigation, undo, multiple monitors, scaling, popup placement, and taskbar hide/show transitions. Inspect representative renders for clipping and contrast. Distinguish render checks from real desktop tests.
- Keep manual updates pointed to this fork. Preserve backwards compatibility with existing user settings and the expected SmoothLite.exe asset.
- Keep Start centred on the active display. Anchor other flyouts to their controls. Respect reduced motion, check focus and avoid idle animation or polling. Keep AI usage limits separate from the disabled Codex activity indicator.

## Release

For owner-approved local work on the development PC, automatically commit and push the tested change after the [source checks](tools/WORKFLOW.md#source-changes). Review the exact outgoing commits and recheck Actions before any push. Stop if the scope, account or remote state is unexpected. Never replace an existing tag, draft or release. Publishing a release, installing it and restarting the app each require separate approval. Verify both asset digests, the published commit and the previous updater's response. Leave installation to the user through the integrated updater.
