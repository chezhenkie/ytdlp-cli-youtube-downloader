# ytsumrizer v2.17.0

The post-audit hardening release. The menu, keys, settings schema (18 keys), payloads and packaged selftest (186 checks) are the same as v2.16.1 apart from the fixes below.

## What changed vs v2.16.1

- **The v2.16.1 audit fixes.** Subprocesses carry deadlines and output caps and are killed and joined on stop; remote text is sanitised before it is painted; the settings save is symlink-safe and synced; updater rollback restores on any failure and the selftest gate is timed; the packaged selftest is hermetic with exact argv pins and its 186 total enforced by the binary; workflow actions are pinned to full SHAs, every cargo build, test, clippy and check invocation carries --locked, checkouts carry no stored credentials, and the toolchain comes from the one pin in rust-toolchain.toml; the glibc floor, the bundle rust gate and the musl static proofs are asserted in CI; install.sh validates its version input, requires an executable payload and swaps reinstalls atomically with a trap; the macOS uninstaller only removes its own link and both uninstallers warn that settings go with the tree; the Windows installer keeps exactly one PATH entry across spellings. The audit record closed at Step 5 with every accepted finding ticked.
- **Stage lines stay inside the frame.** No title line is painted in any pass, the live label is cut to the console width so the stage row never wraps, every verdict freezes to the same "..." frame, and the done line keeps its size while its name is cut with an ellipsis inside the frame.

## What is in this release

| file | size | contains |
|---|---|---|
| `ytsumrizer-v2.17.0-windows.zip` | 43.5 MB | Windows x86_64: ytsumrizer.exe, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static x64 build), the statically linked srtstripper, the bundled md converter and the README images. Nothing else to install. |
| `ytsumrizer-v2.17.0-windows-setup.exe` | 35.4 MB | Windows installer carrying the same x86_64 tree: per-user install, no admin prompt, `ytsumrizer` on PATH, with an uninstaller. |
| `ytsumrizer-v2.17.0-windows-arm64.zip` | 46.7 MB | Windows on arm64: the arm64 ytsumrizer.exe, the arm64 yt-dlp onedir tree, the arm64 static srtstripper, the x64 ffmpeg and the arm64 md converter under Windows 11. Unpack and run; both exe files are statically linked. |
| `ytsumrizer-v2.17.0-linux.tar.gz` | 63.5 MB | Linux x86_64: ytsumrizer, the yt-dlp onedir tree, ffmpeg (the same pinned build, static x64), the srtstripper, the md converter and the README images. Nothing else to install. |
| `ytsumrizer-v2.17.0-linux-arm64.tar.gz` | 61.7 MB | Linux arm64: the arm64 ytsumrizer, the arm64 yt-dlp onedir tree, the arm64 ffmpeg, the arm64 srtstripper, the md converter and the README images. Nothing else to install. |
| `ytsumrizer-v2.17.0-linux-musl.tar.gz` | 3.5 MB | Alpine and other musl systems on x86_64: the cli, the static musl srtstripper, the static md converter and the README images. Get the download runtime with `apk add yt-dlp`; that package pulls ffmpeg and the JS runtime with it. |
| `ytsumrizer-v2.17.0-linux-arm64-musl.tar.gz` | 3.2 MB | Alpine and other musl systems on arm64: the arm64 cli, the static arm64 musl srtstripper, the static arm64 md converter and the README images. Get the download runtime with `apk add yt-dlp`. |
| `ytsumrizer-v2.17.0-macos-arm64.pkg` | 71.5 MB | macOS installer for Apple silicon: ytsumrizer, the yt-dlp onedir tree, ffmpeg (shaka-project 8.1.2 static arm64 build), the srtstripper, the md converter and the README images. Nothing else to install. |

The six products with third-party binaries carry GPL-2.0.txt and GPL-3.0.txt inside. THIRD-PARTY-NOTICES.md in every artifact names the exact asset and digest of every bundled binary, the per-platform md converters included. The two musl bundles ship no yt-dlp or ffmpeg; their converter is the static linux build named there.

## Checksums

```
490c76bb8f3fd3ecd4ee378ec41bee4b918f5abedb15280a64ff223bc56f377d  ytsumrizer-v2.17.0-linux-arm64-musl.tar.gz
8ba1a71f7d547100e472e1628d7b5b6567b20f73e6a9b9f0369641bdc89acf40  ytsumrizer-v2.17.0-linux-arm64.tar.gz
a6fd5d015ceb3eadc5176ca71de928be482e13c449daded444e2236373fbb5c1  ytsumrizer-v2.17.0-linux-musl.tar.gz
bf25286131a7ad85dd275d507bf69164bf217b42f62a0f2feced5ce2f20b3d94  ytsumrizer-v2.17.0-linux.tar.gz
fe61b1540109d944c1043830d0dd3b57fd7e0109e25c0d04e7a8fa81c2fb7d2b  ytsumrizer-v2.17.0-macos-arm64.pkg
2ea513a58c37fcc3108cae16e30c9ab47c95a084b463c3d6d97bed4a2fb0ba5d  ytsumrizer-v2.17.0-windows-arm64.zip
094f0e0dc14656c3ab28220d30c3794eff47dbe6fa2354b22c7efbc05899631c  ytsumrizer-v2.17.0-windows-setup.exe
119811f4788ddee2a1c00f3f9cd81bd9dbf5256bf25c736441a599d21c1a0adf  ytsumrizer-v2.17.0-windows.zip
```

No release since v2.1.1 publishes a bare cli image: the updater lifts the cli out of the platform bundle instead.

## Verified

Built by bundles.yml run 48790895548 on 9996027; all seven bundle jobs are green behind the rust-gate job: windows x64 bundle plus setup, windows arm64, linux x64, linux arm64, linux musl, linux arm64 musl and the macOS pkg. Each job ran the packaged selftest 186/0 on its own native runner, asserted its payload digests, tree counts and `resources/` images, and run-proved its platform converter build on a markdown fixture. Both windows jobs asserted the PE import tables of the cli and the srtstripper; the setup and pkg jobs installed, ran and uninstalled their products, the pkg job also asserting the converter's 11.0 deployment target under the 15.0 floor. rust.yml run 48790339141 on 9996027 is green on windows, ubuntu and macos-15, including fmt, clippy with warnings denied, the unit tests, the three integration suites and the dependency audit.

Local proof from the CI bytes: every product hash-matches its SHA256SUMS row. The windows zip expands with 139 `_internal` files, both images and the x64 converter, answers selftest 186/0, reads FileVersion 2.17.0.0, and both its exe files pass the PE gate (the cli with 13 imports, the srtstripper with 3); its `--mdconvert` converted a fixture markdown. The windows arm64 zip carries 135 `_internal` files, both images and the arm64 converter (no x64 converter), srtstripper 71ef1151... and the x64 ffmpeg 4044b392.... The linux tar carries 147 `_internal` files and both images, and its payloads hash to the pins (ffmpeg 9eac5b2b..., srtstripper 7cf020eb..., converter 9d151b7f...). The linux arm64 tar carries 145 `_internal` files and both images, and its payloads hash to the pins (ffmpeg 6e7b1d7d..., srtstripper 8320b0f4..., converter d0f2a279...). The musl tar carries only bin/srtstripper (8e7010cb...) with the static converter (9d151b7f...). The arm64 musl tar carries only bin/srtstripper (ccca994e...) and the static arm64 converter (d0f2a279...). The bundles carry the README and both images of the build commit: README.md ef7ee13d..., `resources/screenshot ytsumrizer.png` 30b77113... and `resources/archify flow ytsumrizer.png` a37c50ca... equal the repository files.

The suite at this commit is 330 lib tests (328 passing, 2 ignored) and three integration suites, all green.

## Requirements

None beyond the bundle: no Python, no runtime, no redistributable. Both Windows binaries are statically linked. The musl bundles take their yt-dlp and ffmpeg from the system packages. macOS 15 or newer on Apple silicon, because the bundled ffmpeg sets that floor.

## License

The menu, the launchers and the defaults are MIT. The bundled md converter is MIT, copyright 2026 westercoder (see THIRD-PARTY-NOTICES.md). yt-dlp is Unlicense, and ffmpeg in the glibc bundles and the installers is GPL-2.0-or-later. The six artifacts that carry ffmpeg ship GPL-2.0.txt and GPL-3.0.txt; every artifact ships THIRD-PARTY-NOTICES.md.
