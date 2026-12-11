# Requirements - ytsumrizer

What a machine needs to run a release bundle. Installation steps are in `README.md`; archive sizes and digests are in `RELEASE-NOTES.md`.

## Supported systems

| System | Artifact | Requirement |
|---|---|---|
| Windows x64 | `setup.exe` or zip | Windows 10 or newer (64-bit) for `setup.exe`; the zip runs from any folder on a 64-bit Windows installation. The setup installs for the current user and needs no administrator. |
| Windows on Arm | arm64 zip | Windows 11 on Arm. The bundle carries the x64 ffmpeg, which runs under emulation; no arm64 installer is published. |
| Linux x64, glibc | tar.gz or `install.sh` | A glibc-based x86_64 distribution at glibc 2.39 or newer. The glibc bundles are built on ubuntu-24.04 and CI asserts the cli needs no symbol above GLIBC_2.39. |
| Linux arm64, glibc | tar.gz or `install.sh` | A glibc-based aarch64 distribution at glibc 2.39 or newer. The same build base and ceiling apply. |
| Linux x64 or arm64, musl | tar.gz | Alpine or another musl distribution, with yt-dlp installed through `apk`. |
| macOS arm64 | pkg | macOS 15 or newer on Apple silicon. Intel Macs are not supported. |

## Runtime

- The Windows, Linux glibc and macOS bundles carry the cli, yt-dlp with its Python runtime in `bin/_internal`, ffmpeg, the srt stripper and the platform converter in `resources/`. No Python, ffmpeg, Node.js or Visual C++ redistributable has to be installed; both Windows binaries are statically linked.
- The musl bundles carry the cli, the srt stripper and the static converter. No yt-dlp or ffmpeg is bundled; `apk add yt-dlp` installs yt-dlp, ffmpeg and the JS runtime they rely on.
- Node.js is optional. When `node` is on PATH, the cli passes `--js-runtimes node` to yt-dlp.

## Disk

- The installed bundle is larger than the archive because it carries yt-dlp's `_internal` Python tree and ffmpeg. The release notes list the archive size for each platform.
- The output folder must have room for the files being downloaded and for the `.ytsumrizer-tmp` work folder during a run. The work folder is removed when the run ends.
- The program folder must be writable: `config/settings.json` is written beside the executable, and a self-update replaces the executable.

## Network

- Outbound HTTPS. Downloads reach the sites yt-dlp supports; `install.sh`, the release check and the updater reach `github.com`, `api.github.com` and the release asset host GitHub redirects to (`objects.githubusercontent.com`).
- No inbound port is opened and no service runs.
- Proxy settings are read from `ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY`, in upper or lower case. On Windows the system proxy is used when no variable is set.

## Terminal and clipboard

- The menu needs an interactive terminal; the four direct keys answer a bare keypress.
- Without a terminal, as with piped input, `--check` or `--selftest`, the output is plain, without colors or animation.
- The direct keys read the system clipboard. Windows and macOS provide one; on Linux one of `wl-paste`, `xclip` or `xsel` must be on PATH. Without one, paste the link at the prompt.

## Permissions

- Windows: no administrator for the setup. It installs into `%LOCALAPPDATA%\Programs\ytsumrizer`, adds that folder to the user PATH and creates a Start Menu entry. An unpacked zip needs a writable folder.
- Linux: no root for `install.sh`. It needs `curl`, `tar`, `awk` and `sha256sum` or `shasum`, installs into `~/.local/share/ytsumrizer` and links `~/.local/bin/ytsumrizer`; `~/.local/bin` must be on PATH. Installing yt-dlp on musl with `apk` needs root or sudo.
- macOS: the pkg needs an administrator account, installs into `/usr/local/ytsumrizer` and links `/usr/local/bin/ytsumrizer`. The postinstall gives the tree to the console user so settings and updates can be written. Removal: `sudo /usr/local/ytsumrizer/uninstall-macos.sh`.
- The Windows setup and the macOS pkg are unsigned. Windows SmartScreen needs More info > Run anyway; macOS needs System Settings > Privacy & Security > Open Anyway at first launch.

## Build from source

- The pinned Rust toolchain 1.98.0, installed by rustup from `rust-src/rust-toolchain.toml`.
- From `rust-src/`, `cargo build --release -p ytsumrizer` writes `target/release/ytsumrizer` (`ytsumrizer.exe` on Windows).
- The rust workflow's width-table and PE import checks run on Python 3.14 (ubuntu) and 3.14.4 (windows PE job); the bundle jobs' PE checks run on Python 3.13; a normal build and the Rust tests do not need Python.
