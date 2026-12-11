# ytsumrizer

ytsumrizer - youtube summarizer downloader - user friendly with nice cli

A menu-driven wrapper around [yt-dlp](https://github.com/yt-dlp/yt-dlp). Copy a YouTube link, start `ytsumrizer`, press `0`, and the download runs with the saved defaults. The menu holds the container, resolution, audio format, output folder, filename template, subtitle, playlist and update settings; every change is written to `config/settings.json` as it is made.

yt-dlp performs the download. This project adds the menu, the defaults, the progress display, the subtitle pass, the srt stripper and the updater. It runs the official yt-dlp build unmodified and is not affiliated with or endorsed by the yt-dlp project.

The cli is a native Rust binary for Windows x64 and arm64, Linux x64 and arm64 on glibc or musl, and macOS arm64. The Windows, glibc and macOS bundles carry everything: the cli, yt-dlp with its Python runtime, ffmpeg, the srt stripper and the platform converter.

![ytsumrizer menu](resources/screenshot%20ytsumrizer.png)

The four key rows sit above the numbered menu under the light blue clipboard line. `s` takes a stripped summary, `a` audio only, `v` video only, `0` video with sound and subtitles; each one works on the links on the clipboard.

## Use

The four direct keys work on the clipboard: `0` video with sound and subtitles, `s` the stripped summary, `a` audio only, `v` video only. The last three leave the stored settings untouched. The summary also saves the video description as a `.txt` beside the text, so its links and context are at hand. When no subtitle text can be made, the summary asks whether to download the audio only for transcribing; `y` starts it and `n` skips it. With no subtitle file to strip it first writes the alpha text where the stripped text would land, with `no subtitles available` inside; an accepted audio-only run removes that placeholder again. While a download runs, no title line is painted; the resolved name appears in the verdict line.

Several links can be taken at once. Spaces, commas and line breaks separate them; a link keeps its own characters. The keys run the list in order, the menu repaints before each link, and `url i of n` names the current one; escape stops the current download and the rest of the list.

Menu row 1 asks for the same four modes first and then takes one link per line, or a whole paste; an empty line starts the downloads.

For a single run without the menu:

```
ytsumrizer https://youtu.be/xxxx
```

One-shot overrides: `-f` container, `-r` height, `-a` audio only, `--af` audio format, `-o` output folder, `--template` filename template, `--subs` and `--playlist`. They apply to that run and are never saved. `ytsumrizer --check` prints the resolved paths and the yt-dlp check result.

Output goes to `ytsumrizer-downloads` on the desktop when a desktop folder is known, otherwise in Downloads, otherwise beside the program. Row 5 changes the folder, and a saved folder is used as given. Escape during a download removes the partial files.

### The menu

| Row | Setting | Default |
|---|---|---|
| 1 | download a list | asks for the mode first |
| 2 | container | mp4 |
| 3 | resolution | 1080p |
| 4 | audio format | mp3, quality 0 |
| 5 | output folder | desktop, else Downloads |
| 6 | filename template | `%(title)s` |
| 7 | subtitles | on, `en` |
| 8 | srt stripper | off, text mode |
| 9 | info field | off |
| 10 | playlist | off |
| 11 | reset defaults | |
| 12 | update yt-dlp and the cli | |
| 13 | auto update | on, daily check |
| 14 | quit | |

An agent can do the summary run for you. Ask with `@ytsumrizer` plus one or more YouTube links, and the agent downloads the subtitles, strips them, writes a markdown summary per video, converts each summary to html and cleans up its downloads. The prerequisite is an installed, current ytsumrizer on PATH whose bundle carries the platform converter in `resources/`, which the conversion step runs. When the product is missing or too old, the agent offers to install the current release for you and installs nothing without your agreement.

## Install

### Windows

Download the setup and run it. It installs for the current user without an administrator prompt, puts the program in `%LOCALAPPDATA%\Programs\ytsumrizer`, adds that folder to PATH and creates a Start Menu entry. The file is unsigned, so SmartScreen may warn: More info, then Run anyway. Remove it from Windows Settings > Apps, or run the uninstaller in the install folder. The zip needs no install: unpack it and run `ytsumrizer.exe` from any folder.

On arm64, unpack the arm64 zip and run `ytsumrizer.exe`; there is no arm64 installer.

### macOS

Download the pkg and open it. It installs to `/usr/local/ytsumrizer`, links `/usr/local/bin/ytsumrizer` and needs macOS 15 or newer on Apple silicon. The package is unsigned, so macOS blocks the first open: System Settings > Privacy & Security, Open Anyway, then confirm. Remove it with `sudo /usr/local/ytsumrizer/uninstall-macos.sh`.

### Linux

Unpack a tar.gz and run `./ytsumrizer`, or use the installer:

```
curl -fsSL https://raw.githubusercontent.com/chezhenkie/ytsumrizer/main/install.sh | sh
```

It fetches the newest release, checks the digest, unpacks to `~/.local/share/ytsumrizer` and links `~/.local/bin/ytsumrizer`. Nothing runs as root. `sh -s -- --version <tag>` pins a release from v2.15.0 on (older tags carry the ytdlp-cli asset names) and `sh -s -- --uninstall` removes the tree and this installation's link; a foreign link stays. On musl systems the script takes the musl bundle; `apk add yt-dlp` provides yt-dlp, ffmpeg and the JS runtime.

### Agent skill

The skill is the `agent-skill` folder in this repository. Clone the repository and copy `agent-skill` into the skills path of your agent as `ytsumrizer`:

```sh
git clone https://github.com/chezhenkie/ytsumrizer.git
```

| Agent | All projects | One project |
|---|---|---|
| OpenCode | `~/.config/opencode/skills` | `.opencode/skills` |
| Codex | `~/.agents/skills` | `.agents/skills` |
| Pi | `~/.pi/agent/skills` | `.pi/skills` |
| OMP | `~/.omp/agent/skills` | `.omp/skills` |

In the clone the source is `ytsumrizer/agent-skill`. The folder name must match the `name` field in `SKILL.md`. Restart the agent if the skill does not appear. The product itself is installed separately (see Install above); the skill folder carries no binary.

| Agent | Invocation |
|---|---|
| OpenCode | `@ytsumrizer` |
| Codex | `$ytsumrizer` |
| Pi | `/skill:ytsumrizer` |
| OMP | `/skill:ytsumrizer` |

Example request: `@ytsumrizer https://youtu.be/xxxx`

## Requirements

What a machine needs to run a bundle. The full detail is in `requirements.md`; the summary is:

- Supported systems: 64-bit Windows (the setup needs Windows 10 or newer, installs for the current user and needs no administrator; Windows 11 on Arm takes the arm64 zip), glibc 2.39 or newer Linux on x86_64 and aarch64 (the glibc bundles are built on ubuntu-24.04 and CI asserts the cli needs no symbol above GLIBC_2.39), Alpine or another musl Linux with yt-dlp installed through `apk`, and macOS 15 or newer on Apple silicon (Intel Macs are not supported).
- Runtime: the Windows, Linux glibc and macOS bundles carry the cli, yt-dlp with its Python runtime, ffmpeg, the srt stripper and the platform converter, so no Python, ffmpeg, Node.js or Visual C++ redistributable has to be installed and both Windows binaries are statically linked. The musl bundles carry the cli, the srt stripper and the static converter; `apk add yt-dlp` provides yt-dlp and ffmpeg. Node.js is optional: when `node` is on PATH the cli passes `--js-runtimes node` to yt-dlp.
- Disk and network: the program folder must be writable (`config/settings.json` sits beside the executable and a self-update replaces it) and the output folder must have room for the downloads and the work folder. Outbound HTTPS only, to the sites yt-dlp supports and to GitHub for `install.sh`, the release check and the updater; no inbound port is opened and no service runs. Proxy settings come from `ALL_PROXY`, `HTTPS_PROXY`, `HTTP_PROXY` and `NO_PROXY`, or from the system proxy on Windows.
- Terminal and clipboard: the menu needs an interactive terminal and the direct keys read the system clipboard. On Linux one of `wl-paste`, `xclip` or `xsel` must be on PATH, or paste the link at the prompt instead.
- Permissions and signing: the Windows setup needs no administrator; the macOS pkg needs an administrator account; `install.sh` needs no root but does need `curl`, `tar`, `awk` and `sha256sum` or `shasum`, and `~/.local/bin` on PATH. The Windows setup and the macOS pkg are unsigned (SmartScreen: More info, then Run anyway; macOS: Open Anyway at first launch).
- Agent skill: the ytsumrizer product installed and on PATH (see Install above); the skill folder alone runs nothing. The conversion step runs the converter from the bundle's `resources/`; every current bundle carries its platform build there.

## Bundles

| Platform | File | Contents |
|---|---|---|
| Windows x64 | `ytsumrizer-<ver>-windows.zip` | cli, yt-dlp with its runtime, ffmpeg, srt stripper, converter |
| Windows x64 installer | `ytsumrizer-<ver>-windows-setup.exe` | the same payload, per-user install and PATH entry, converter included |
| Windows arm64 | `ytsumrizer-<ver>-windows-arm64.zip` | arm64 cli, yt-dlp and srt stripper, x64 ffmpeg and arm64 converter |
| Linux x64 | `ytsumrizer-<ver>-linux.tar.gz` | cli, yt-dlp with its runtime, ffmpeg, srt stripper, converter |
| Linux arm64 | `ytsumrizer-<ver>-linux-arm64.tar.gz` | the same payload, arm64 builds, converter included |
| Linux x64, musl | `ytsumrizer-<ver>-linux-musl.tar.gz` | cli, srt stripper and converter; yt-dlp and ffmpeg from apk |
| Linux arm64, musl | `ytsumrizer-<ver>-linux-arm64-musl.tar.gz` | the same, arm64 builds |
| macOS arm64 | `ytsumrizer-<ver>-macos-arm64.pkg` | cli, yt-dlp with its runtime, ffmpeg, srt stripper, converter |

`<ver>` is the release tag. The release notes for each tag carry the sizes and sha256 digests, and `install.sh` checks the digest before it unpacks.

## The folder after install

```
ytsumrizer.exe
bin/yt-dlp.exe
bin/_internal/
bin/ffmpeg.exe
bin/srtstripper.exe
resources/
README.md
CHANGELOG.md
LICENSE
THIRD-PARTY-NOTICES.md
GPL-2.0.txt
GPL-3.0.txt
```

`ytsumrizer.exe` is the program. `config/settings.json` is not in the bundle; the first run creates it beside the program with the menu defaults. `bin/` holds what the program starts: `yt-dlp.exe` with its `_internal` folder, `ffmpeg.exe` and `srtstripper.exe`. `resources/` holds the images shipped with the bundle and the platform converter beside them (on Windows x86_64 the converter file is `foton-md-html-converter-x64.exe`; the other bundles stage their platform build under its own name). The Windows, Linux glibc and macOS bundles also carry `README.md`, `CHANGELOG.md`, `LICENSE`, `THIRD-PARTY-NOTICES.md`, `GPL-2.0.txt` and `GPL-3.0.txt` beside the program (macOS also carries `uninstall-macos.sh`); the musl bundles carry the four documents without the GPL texts. Linux and macOS use the same names without `.exe`. The musl bundles carry only `bin/srtstripper`; their yt-dlp and ffmpeg come from `apk add yt-dlp`.

`bin/_internal` is the Python runtime yt-dlp runs on: the interpreter, its standard library, certificates and the modules it imports. yt-dlp is a Python program, so its official build ships that runtime beside the launcher; the installer or archive installs it once, and yt-dlp starts from it directly. It is private to this folder and must stay beside the launcher: nothing is installed system-wide, no background process runs, and removing the folder removes all of it.

## Flow

[![The download and subtitle path in the process flow](resources/archify%20flow%20ytsumrizer.png)](https://chezhenkie.github.io/ytsumrizer/)

The interactive process flow is published at [chezhenkie.github.io/ytsumrizer](https://chezhenkie.github.io/ytsumrizer/). Its source is `docs/flow.workflow.json`, next to the published render.

## Limits

- The Windows arm64 zip is the one mixed-architecture bundle: it carries the x64 ffmpeg, which Windows 11 runs under emulation.
- The musl bundles carry the cli, the srt stripper and the static converter only. `apk add yt-dlp` provides the download runtime, and that package follows its own release schedule.
- The macOS pkg is unsigned and supports macOS 15 or newer on Apple silicon. Intel Macs are not covered.
- yt-dlp changes as YouTube changes. A format that yt-dlp cannot extract is outside this wrapper; row 12 updates the bundled yt-dlp.
- Subtitles are requested in the configured language. When YouTube serves another track instead, the pass tries the offered tracks and reports each try; a translated caption request can be refused with HTTP 429.
- Merging containers and converting subtitles to srt need ffmpeg. Every Windows, Linux glibc and macOS bundle carries it.
- The work folder is `.ytsumrizer-tmp` under the output folder. It is removed when the run ends, so a large download needs the disk space and a writable output folder.
- The converter ships per platform in `resources/`, the static linux builds also in the musl bundles. An install whose `resources/` predates the per-platform pin reports the converter not found on Linux and macOS until the bundle is reinstalled. A Windows install from v2.16.0 carries the x64 converter, which the finder still accepts as a fallback on every platform.
- `--update` and the tree updater do not refresh `resources/`. The converter changes only when a bundle is reinstalled.

## Checksums

Every release publishes the sizes and sha256 digests of its files in `RELEASE-NOTES.md`; `install.sh` and the cli updater check what they take. No release since v2.1.1 publishes a bare cli image, so the updater lifts the cli out of the platform bundle.

The bundled yt-dlp is the official onedir build for the platform. The bundled ffmpeg is the pinned shaka-project/static-ffmpeg-binaries build for the platform; `THIRD-PARTY-NOTICES.md` in each bundle names the exact asset and digest. The musl bundles ship neither.

## Files

| File | Purpose |
|---|---|
| `README.md` | This page |
| `install.sh` | Linux installer, served from the main branch |
| `agent-skill/SKILL.md` | Agent skill: trigger, workflow, summary rules and hard rules |
| `resources/` | Menu capture and process-flow image; every bundle also carries its platform converter there (on Windows x86_64, `foton-md-html-converter-x64.exe`) |
| `requirements.md` | What a machine needs to run a release bundle |
| `specsheet/` | Binding specification, starting at `00-overview.md` |
| `rust-src/` | Rust workspace, the cli and its tests |
| `docs/` | GitHub Pages entry, the published flow and its source JSON |
| `CHANGELOG.md` | Version history |
| `RELEASE-NOTES.md` | Sizes and digests of the current release |
| `LICENSE` | MIT license text shipped in every bundle |
| `THIRD-PARTY-NOTICES.md` | Bundle licensing and payload pins |
| `audit/` | The two closed audit records under `audit/records/` |
| `.github/workflows/` | CI and bundle assembly |

## Build

From `rust-src/`:

```
cargo build --release -p ytsumrizer
```

The binary lands at `target/release/ytsumrizer` (`ytsumrizer.exe` on Windows), and `rust-toolchain.toml` pins the toolchain. A locally built binary looks for yt-dlp and ffmpeg in `bin/` beside itself, then on PATH.

## Check

From `rust-src/`:

```
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

CI runs the same checks on Windows, Linux and macOS, with the menu width and printable-text pins, the musl cross-check and `cargo audit` on Linux. The packaged selftest, `ytsumrizer --selftest`, runs in every bundle and in the bundle build.

## Licensing

The menu and the defaults are MIT; see `LICENSE`.

yt-dlp, which performs the download, is Unlicense, a public-domain dedication, and ships its own `THIRD_PARTY_LICENSES.txt` for the libraries inside it.

The Windows zip, the setup, the Windows arm64 zip, the two Linux glibc tars and the macOS pkg carry ffmpeg under the GNU General Public License version 2 or later, with parts under version 3 or later. `GPL-2.0.txt` and `GPL-3.0.txt` ship with it, and `THIRD-PARTY-NOTICES.md` points at the source for each build.

The musl bundles carry no ffmpeg and no yt-dlp; those are the system packages.
