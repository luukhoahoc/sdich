# Brief: sdich on Windows and macOS, release 0.2.0

Facts were checked on 2026-12-27 unless a line says otherwise.

## Problem
sdich runs on Hyprland only.

- `crates/app/src/main.rs` prints "no window for this system yet" on every system but Linux. `crates/platform` holds only Hyprland code.
- 0.1.0 brings CI and a ready-made download for Linux on x86_64. Windows and macOS have nothing.
- The core and the command line already build for Windows: `cargo build -p sdich-core -p sdich-cli --target x86_64-pc-windows-gnu` finished without an error in a container. Their Windows program was not started yet.
- Foxtran, the app that started the idea, is for Windows only. Its users cannot use sdich today.

## Audience
People on Windows 11 and macOS who read and write in two languages every day and do not build programs. Then Hyprland users who want a ready-made package.

## Outcome
A person downloads sdich on Windows, macOS or Linux, opens it, selects text in the browser and reads the translation beside the pointer. No compiler, no API key.

## Direction
**Chosen**

- **One app, three desktops.** The popup, window, settings, providers and texts stay shared. Only the desktop layer differs, behind one interface in `sdich-platform`.
- **GPUI stays.** GPUI 0.3.0 has native Windows (DirectX 11) and macOS (Metal) backends, and both can show a popup without activating it.
- **Windows first, then macOS.** The author has a real Windows installation to test on. For macOS a colleague with an Intel Mac can test. The shared work comes before both.
- **Betas before 0.2.0.** Each system gets a beta as soon as reading and replacing work there.
- **Release without paid certificates first.** The install page says plainly which warning appears and why.

**Rejected**

- **A second app per system (C#, Swift):** three code bases for one behaviour.
- **Tauri or Electron:** a rewrite of a UI that works.
- **One big release at the end:** the first feedback would come after all the work is done.
- **Niri and Sway first:** they stay on the roadmap, after this work.
- **Azure Artifact Signing:** Microsoft offers it to individuals in the United States and Canada only.

## Sources
- GitHub runners, free for public repositories, with Windows x64 and macOS on Apple silicon and Intel: https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- The macOS runner image allows `/bin/bash` to use Accessibility and to post events: https://github.com/actions/runner-images/blob/main/images/macos/scripts/build/configure-tccdb-macos.sh
- SignPath Foundation, free signing for open source; the project must already be released: https://signpath.org/terms
- Azure Artifact Signing, countries: https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart
- Apple Developer Program, 99 USD a year: https://developer.apple.com/programs/enroll/
- Homebrew disables casks that fail Gatekeeper: https://github.com/Homebrew/brew/issues/20755
- Accessibility grants follow the signature, so an ad-hoc signed app loses them with each build: https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements
