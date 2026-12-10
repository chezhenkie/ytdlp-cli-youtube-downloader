third-party notices
===================

This bundle contains five independently licensed projects. They are separate
programs that work together because one invokes the other; each keeps its own
license.

Which of the five are inside a given artifact: the windows zip, the windows
setup.exe and the windows arm64 zip carry yt-dlp, ffmpeg, srtstripper and the
converter; the linux glibc tars and the macOS pkg carry yt-dlp, ffmpeg,
srtstripper and the converter; the linux-musl bundles carry ytsumrizer, the
musl build of srtstripper and the static linux converter only - there
yt-dlp and ffmpeg come from the system package manager (on Alpine, apk add
yt-dlp pulls ffmpeg with it).

1. ytsumrizer - the menu and the defaults
   MIT License. See LICENSE in this bundle.

2. yt-dlp - performs every download
   The Unlicense, a public domain dedication.
   https://github.com/yt-dlp/yt-dlp
   The bundled copy is the official onedir build - `bin/yt-dlp[.exe]` plus its
   `_internal` runtime folder - unpacked from the yt-dlp release zip unchanged;
   menu item 12 replaces the pair as a tree. It ships its own
   THIRD_PARTY_LICENSES.txt listing every library inside it. That file is part
   of yt-dlp's own distribution and is not reproduced here. In the linux-musl bundle yt-dlp is not bundled at all; the
   system's own copy and its license file apply.
   Release 2026.08.19, pinned per platform:
   - Windows (x64): yt-dlp_win.zip,
     sha256 30b4c14aafab6082becff7881e41b76df46dc43ea7633479410a91e29da492bf
   - Windows (arm64): yt-dlp_win_arm64.zip,
     sha256 2ad49db7429a6204721f711a44199a8c9fa8d5df2183dd7fedc4ef6c9e2e50d3
   - Linux (x64): yt-dlp_linux.zip,
     sha256 32e72032766bef9199d99d15beb69fd52e46df8f8b06f0d8745db59e04d339e9
   - Linux (arm64): yt-dlp_linux_aarch64.zip,
     sha256 4e27ad43f3a34bacffd078694eb3edbb4e3b378e7da44edab2be02e98555516e
   - macOS (arm64): yt-dlp_macos.zip,
     sha256 07e54b0865303c864006925913bce2604f8ee8cc6f18699bac9c309f9328a6d8

3. ffmpeg - merging, audio extraction and subtitle conversion
   Present in every glibc bundle and in the macOS pkg; the linux-musl bundles
   do not contain it. The windows arm64 bundle carries the x64 build below:
   no arm64 windows build is published by the provider, and Windows 11 runs the
   x64 binary under emulation.
   Copyright (c) 2000-2026 the FFmpeg developers.
   The builds shipped here are configured --enable-gpl --enable-version3, so
   they are distributed under the GNU General Public License version 2 or later,
   and they include components licensed under GPL version 3 or later. The full
   text of GPL version 2 and of GPL version 3 both ship in every bundle that
   carries ffmpeg, as GPL-2.0.txt and GPL-3.0.txt.

   Corresponding source. FFmpeg's own source is published at
   https://ffmpeg.org/download.html and in the git repository at
   https://github.com/FFmpeg/FFmpeg. All four bundled builds come from one
   provider, shaka-project/static-ffmpeg-binaries release n8.1.2-1, built from
   the ffmpeg n8.1.2 tree with libvpx 1.16.0, svt-av1 4.1.0, x264, x265 4.2,
   lame 3.100, opus 1.6.1 and mbedtls 3.4.1. The build script and the CI
   workflow that produce these binaries live in that same repository:
   https://github.com/shaka-project/static-ffmpeg-binaries

   - Windows build: asset ffmpeg-win-x64.exe
     sha256: 4044b3924c977ad31229d504c5d5b8685f9553124fbaff6e9c99048b42830341
   - Linux build: asset ffmpeg-linux-x64
     sha256: 9eac5b2b5076db5ff853a6fa0dcd6b8de7d0cac8481eadda6c47cd935825f1ee
   - Linux build (arm64): asset ffmpeg-linux-arm64
     sha256: 6e7b1d7d1aa8c35e3fedd78a140aa0968717aeb7386ecfb0ee00773d9f0a4503
   - macOS build (arm64): asset ffmpeg-osx-arm64
     sha256: e7b9fcd97f95f333512d6e8b8ac24d9dbc08f189f36047695499bd7b57214b22

   ffmpeg is free software. You may use, study, modify and redistribute it under
   the terms of the GNU General Public License, exactly as its authors intend.
   Nothing in this bundle, and nothing in ytsumrizer's own license or
   documentation, adds to, limits or restricts the rights the GPL grants you
   for ffmpeg.

4. srtstripper - writes the timecode-stripped copy next to a downloaded
   subtitle (menu item 8)
   MIT License, same author as ytsumrizer (chezhenkie).
   https://github.com/chezhenkie/srt-subtitle-stripper
   Released as v1.6.6; the pinned builds shipped in bin/:
   - Windows (x64): srtstripper-windows-x86_64.exe,
     sha256 721929f7502441f145f3989d86eca6077667dee227f1a7890f58ab4e4622dbc6
   - Windows (arm64): srtstripper-windows-aarch64.exe,
     sha256 71ef115178f49e600ce13a5cb54a7bad4878a5dc8b6b74fb7f5259de0067191b
   - Linux (glibc): srtstripper-linux-x86_64,
     sha256 7cf020eb59ba80a8b433ffa2f7431c78359fb047ad2527d9a33a3ecf3856ccbe
   - Linux (glibc, arm64): srtstripper-linux-aarch64,
     sha256 8320b0f476bb17188a101d0d9d4ff655a29dad639772e08bb0fbfdf8c8d67064
   - Linux (musl, static, x64): srtstripper-linux-x86_64-musl,
     sha256 8e7010cb7a8a9ed1ff62fc8eaf19ccc9046be9e0359b89889151f2669d8b4812
   - Linux (musl, static, arm64): srtstripper-linux-aarch64-musl,
     sha256 ccca994edaeb31ee381d667d972c68dfe259a3f88359ad592939af28c0af6e17
   - macOS (arm64): srtstripper-macos-arm64,
     sha256 7d45ac7e02ecefa9647690ec52c3ee61ab36be2c41a32b4813f03af224030781
   The linux-musl bundles ship the musl build; the glibc and macOS builds are
   not present there.

5. foton-md-html-converter - converts each markdown summary to html beside
   it (the --mdconvert mode)
   MIT License, copyright 2026 westercoder.
   https://github.com/chezhenkie/foton-md-html-converter
   Released as v1.9.0; the pinned per-platform builds ship in resources/
   under the platform file name:
   - foton-md-html-converter-x64.exe (windows x86_64),
     sha256 5e1d341856dd74ded2ad7815f85a684dbbf8178f0dbde96cf7c7b977c770e416
   - foton-md-html-converter-arm64.exe (windows arm64),
     sha256 508c6069616a0698678de1b126bacee9b2656d61dc7c44dda0af2b633ba0f64a
   - foton-md-html-converter-linux-x64,
     sha256 9d151b7f42a78c0841de762467d27e099d6d3fc143697f9e851e217747e624fa
   - foton-md-html-converter-linux-arm64,
     sha256 d0f2a2790687ef3bbc28630eb965ec65d9998f0332c3471e653c1074460cbefe
   - foton-md-html-converter-macos-arm64,
     sha256 1b3ca242fbd7bbd907b4d0b9773a7ce797d8dc8e490c20455fc5e5e56d08fc40
   The linux builds are static and also run in the musl bundles, which
   stage the same two files.
