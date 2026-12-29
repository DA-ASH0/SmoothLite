# SmoothLite project

This is the Windows x64 desktop taskbar fork at DA-ASH0/SmoothLite. The local checkout is the source of truth for work in progress. Read README.md and check git status before editing. A shallow checkout is fine. Never replace local changes with a fresh clone.

## Working here

- Use local Git, Cargo and GitHub CLI. Work from this repository root. No browser uploads, hosted builds, global credential changes or stored access tokens. If network access fails, report which check failed. Do not switch to Chrome.
- Start with `python tools/smoothlite.py doctor`. Use `python tools/smoothlite.py check` for the network and push dry run. The latter must not publish. If the branch is behind, inspect the remote changes and use a fast-forward only where appropriate. Never force-push.
- Build with locked dependencies. `python tools/smoothlite.py test` runs offline workspace tests. `python tools/smoothlite.py preview` renders sample screens to out/previews without replacing the desktop. Run `python -B -m unittest discover -s tools` after workflow changes.
- Do not stop or restart any process, including SmoothLite or Explorer, without explicit approval. Testing a new build must not launch a second taskbar or change a user's settings. Keep the existing app and its config separate from this repository.
- Keep output under ignored out/ or the local build cache. Review diffs for personal data, secrets, absolute paths and local configuration before committing. Use a GitHub no-reply address. Never include a user's real screenshots in a public release.

## Interaction design

- Preserve the original dark glass style, restrained borders, compact spacing and desktop proportions. Prefer incremental changes on top of existing views. Offer multiple sample renders before substantial redesigns.
- Keep the taskbar locked by default. Allow everyday actions while locked. Put edits behind Unlock taskbar. Use the same four groups in Settings and on the taskbar. Appearance covers visual style and animation. Functionality covers behaviour, positioning and shortcuts. Features covers widgets and tray controls. System covers general preferences, privacy and updates.
- Check keyboard navigation, undo, multiple monitors, scaling, popup placement, and taskbar hide/show transitions. Inspect representative renders for clipping and contrast. Distinguish render checks from real desktop tests.
- Keep manual updates pointed to this fork. Preserve backwards compatibility with existing user settings and the expected SmoothLite.exe asset.

## Release

Build locally. Read tools/WORKFLOW.md before publishing. A request to develop or test a change alone does not authorize publishing. Publish only the requested reviewed version. Verify the commit, asset digests and update response. Do not use the installed app's restart button without permission.
