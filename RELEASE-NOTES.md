# ytsumrizer v2.16.1

The per-platform converter pin. The menu, keys, settings schema (18 keys), payloads and packaged selftest (186 checks) are the same as v2.16.0 apart from the converter builds each bundle carries.

## What changed vs v2.16.0

- **Every bundle carries its platform converter.** The pinned foton-md-html-converter v1.9.0 builds now ship in `resources/` on every platform: the Windows arm64 zip carries the native arm64 build instead of the x64 build under emulation, the Linux and macOS bundles carry their own builds, and the musl bundles carry the static linux builds, so `--mdconvert` works everywhere. One caveat stays: an install updated in place keeps its old `resources/` until a bundle is reinstalled over it, because `--update` still does not refresh `resources/`.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytsumrizer-v2.16.1-windows.zip` | 43.4 MB | Windows x86_64: ytsumrizer.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the statically linked srtstripper, the bundled md converter and the README images. Nothing else to install. |
| `ytsumrizer-v2.16.1-windows-setup.exe` | 35.3 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytsumrizer` on PATH, with an uninstaller. |
| `ytsumrizer-v2.16.1-windows-arm64.zip` | 46.6 MB | Windows on arm64: the arm64 ytsumrizer.exe, the arm64 yt-dlp onedir tree, the arm64 static srtstripper, the x64 ffmpeg and the arm64 md converter under Windows 11. Unpack and run; both exe files are statically linked. |
| `ytsumrizer-v2.16.1-linux.tar.gz` | 63.4 MB | Linux x86_64: ytsumrizer, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper, the md converter and the README images. Nothing else to install. |
| `ytsumrizer-v2.16.1-linux-arm64.tar.gz` | 61.6 MB | Linux arm64: the arm64 ytsumrizer, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper, the arm64 md converter and the README images. Nothing else to install. |
| `ytsumrizer-v2.16.1-linux-musl.tar.gz` | 3.4 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper, the static md converter and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytsumrizer-v2.16.1-linux-arm64-musl.tar.gz` | 3.1 MB | Alpine and other musl systems on arm64: the arm64 cli, the static arm64 musl srtstripper, the static arm64 md converter and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytsumrizer-v2.16.1-macos-arm64.pkg` | 71.4 MB | macOS installer for Apple silicon: ytsumrizer, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper, the md converter and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary, the per-platform md converters included. The two musl bundles ship no yt-dlp or ffmpeg; their converter is the static linux build named there.

## Checksums

```
c1ff4b6c0614259e5798f3c6e95849d630d4e371889ffcc2ebe208d4e78cc15a  ytsumrizer-v2.16.1-linux-arm64-musl.tar.gz
7b047df65101128963313082839dd2490459b989b74145581b99ed6203410d18  ytsumrizer-v2.16.1-linux-arm64.tar.gz
b1b4f80dc8830e994af28bfdfaea887ea687547380d3696e85369fd11ac6aeee  ytsumrizer-v2.16.1-linux-musl.tar.gz
5518c161cb5d5840190e9b2b5022be3b649490215ffcc1d53ef9c20f7ae1379c  ytsumrizer-v2.16.1-linux.tar.gz
5f532902210ef57e9d8656dab66616883e0a29c5921f3fc5bbc0f2f9fe2f3424  ytsumrizer-v2.16.1-macos-arm64.pkg
452142d4ed18f61a87da9666b6009472439b60218b5541781436e7250f46118e  ytsumrizer-v2.16.1-windows-arm64.zip
b268268b65428f9160fcd101b5e42974ea22c12bb91a6eaef3513adba5e79e82  ytsumrizer-v2.16.1-windows-setup.exe
81efb69aa20f27a172e3f44a34633d6cc03c542fd71e2848b766238f3143ca97  ytsumrizer-v2.16.1-windows.zip
```

No release since v2.1.1 publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48544250415 on d517d0c; all seven jobs are green: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images, and run-proved its platform converter build on a markdown fixture. Both windows jobs asserted the PE import tables of the cli and the srtstripper; the setup and pkg jobs installed, ran and uninstalled their products, the pkg job also asserting the converter's 11.0 deployment target under the 15.0 floor. rust.yml run 48544245896 on d517d0c is green on windows, ubuntu and macos-15, including fmt, clippy with warnings denied, the unit tests, the three integration suites and the dependency audit.

Local proof from the CI bytes: every product hash-matches its checksum row. The windows zip expands with 139 `_internal` files, both images and the x64 converter, answers selftest 186/0, reads FileVersion 2.16.1.0, and both its exe files pass the PE gate (the cli with 13 imports, the srtstripper with 3). The windows arm64 zip carries 135 `_internal` files, both images and the arm64 converter (no x64 converter), reads FileVersion 2.16.1.0, and both its exe files pass the PE gate (the cli with 12 imports, the srtstripper with 3). The linux tar carries 147 `_internal` files and both images, answers selftest 186/0, and `--check` resolves the bundled yt-dlp and the bin ffmpeg; its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 7cf020eb..., converter 9d151b7f...). The linux arm64 tar carries 145 `_internal` files and both images, and its payloads hash to the pins (ffmpeg 6e7b1d7d..., srtstripper 8320b0f4..., converter d0f2a279...). The musl tar is static-pie with only bin/srtstripper (8e7010cb...), answers selftest 186/0, and stages the static converter (9d151b7f...). The arm64 musl tar is a static aarch64 binary with only bin/srtstripper (ccca994e...) and stages the static arm64 converter (d0f2a279...). The macOS pkg installed, ran and uninstalled on its runner. The bundles carry the README and both images of the build commit: README.md 4321d34f..., `resources/screenshot ytsumrizer.png` 30b77113... and `resources/archify flow ytsumrizer.png` 08871478... equal the repository files.

The suite at this commit is 266 lib tests (264 passing, 2 ignored) and three integration suites, all green.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. The bundled md converter is MIT, copyright 2026 westercoder (see THIRD-PARTY-NOTICES.md). yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
