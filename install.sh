#!/bin/sh
# ytsumrizer installer for Linux x86_64 and arm64 - no system package, no root.
#
#   curl -fsSL https://raw.githubusercontent.com/chezhenkie/ytsumrizer/main/install.sh | sh
#
# Options (when piped, pass them after sh -s --):
#   --version V   install release V (like vX.Y.Z) instead of the latest
#   --uninstall   remove the tree and the ytsumrizer link
#
# On musl systems (Alpine) the musl bundle is installed automatically: the
# cli, the srtstripper and the static converter - yt-dlp and ffmpeg come
# from the system (apk add yt-dlp; the Alpine package pulls ffmpeg and the
# JS runtime with it).
#
# It downloads the bundle from the GitHub release, verifies its sha256 against
# the Checksums block of that release's RELEASE-NOTES.md, unpacks it to
# ~/.local/share/ytsumrizer and links ~/.local/bin/ytsumrizer. An existing
# config/settings.json survives a re-install. A foreign file or link at the
# link path stops the install; it is never replaced.

set -eu

repo=chezhenkie/ytsumrizer
github=https://github.com/$repo
version=latest
uninstall=no

usage() {
	cat <<'EOF'
usage: install.sh [--version vX.Y.Z] [--uninstall]

  --version V  install release V instead of the latest one
  --uninstall  remove ~/.local/share/ytsumrizer and this installation's ~/.local/bin/ytsumrizer link

On musl (Alpine) the musl bundle (cli, srtstripper and static converter)
is installed and yt-dlp comes from apk. The glibc bundle carries yt-dlp,
ffmpeg, the srtstripper and the platform converter.
EOF
}

die() { echo "install.sh: $*" >&2; exit 1; }

while [ $# -gt 0 ]; do
	case $1 in
		--portable|--lean)
			# one bundle per platform now; the flavour flags are gone
			echo "install.sh: $1 is ignored - one bundle per platform now" >&2
			;;
		--version)
			[ $# -ge 2 ] || die "--version needs a value like vX.Y.Z"
			version=$2
			shift
			;;
		--uninstall) uninstall=yes ;;
		-h|--help) usage; exit 0 ;;
		*) die "unknown option: $1 (try --help)" ;;
	esac
	shift
done

target=$HOME/.local/share/ytsumrizer
link=$HOME/.local/bin/ytsumrizer

if [ "$uninstall" = yes ]; then
	rm -rf "$target"
	if [ -L "$link" ]; then
		case $(readlink "$link") in
			"$target"/*) rm -f "$link"; echo "removed $link" ;;
		esac
	fi
	echo "removed $target (saved settings included)"
	exit 0
fi

[ "$(uname -s)" = Linux ] \
	|| die "Linux only - on macOS download the .pkg from $github/releases/latest (see README)"
case $(uname -m) in
	x86_64|amd64) arch= ;;
	aarch64|arm64) arch=-arm64 ;;
	*) die "no bundle for $(uname -m) - releases carry Linux x86_64 and arm64 builds" ;;
esac
flavour=
musl=
if command -v ldd >/dev/null 2>&1; then
	if ldd --version 2>&1 | grep -qi musl; then
		musl=yes
	elif ldd --version 2>&1 | grep -qi glibc; then
		musl=no
	fi
fi
if [ "$musl" = yes ] || { [ "$musl" != no ] && ls /lib/ld-musl-*.so.1 >/dev/null 2>&1; }; then
	flavour=-musl
fi
command -v curl >/dev/null 2>&1 || die "curl is required"
command -v tar >/dev/null 2>&1 || die "tar is required"
command -v awk >/dev/null 2>&1 || die "awk is required"
if command -v sha256sum >/dev/null 2>&1; then
	sha_tool=sha256sum
elif command -v shasum >/dev/null 2>&1; then
	sha_tool=shasum
else
	die "sha256sum or shasum is required to verify the download"
fi

# The install link is replaced only when it is this installation's own link.
# A foreign file or link is never removed; the uninstall path applies the
# same test.
if [ -L "$link" ]; then
	case $(readlink "$link") in
		"$target"/*) ;;
		*) die "refusing to replace $link - it is not this installation's link; remove it and re-run" ;;
	esac
elif [ -e "$link" ]; then
	die "refusing to replace $link - it is not this installation's link; remove it and re-run"
fi

if [ "$version" != latest ]; then
	case $version in
		v*) ;;
		*) version=v$version ;;
	esac
	printf '%s' "$version" | grep -Eq '^v[0-9]+\.[0-9]+\.[0-9]+$' \
		|| die "--version must be latest or vX.Y.Z: $version"
fi

if [ "$version" = latest ]; then
	base=$github/releases/latest/download
else
	base=$github/releases/download/$version
fi

tmp=$(mktemp -d "${TMPDIR:-/tmp}/ytsumrizer.XXXXXX")
stage=
aside=
cleanup() {
	if [ -n "$aside" ] && { [ -e "$aside" ] || [ -L "$aside" ]; } && [ ! -e "$target" ] && [ ! -L "$target" ]; then
		mv "$aside" "$target" 2>/dev/null || true
	fi
	rm -rf "$tmp"
	if [ -n "$stage" ]; then
		rm -rf "$stage"
	fi
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

echo "fetching the release notes ($version)"
curl -fsSL "$base/RELEASE-NOTES.md" -o "$tmp/notes.md" \
	|| die "cannot fetch RELEASE-NOTES.md - no network, or no such release?"

row=$(grep -E "^[0-9a-f]{64}[[:space:]]+ytsumrizer-v[0-9.]+-linux$arch$flavour\.tar\.gz$" "$tmp/notes.md") \
	|| die "no linux$arch$flavour bundle in the checksums of $version"
[ "$(printf '%s\n' "$row" | awk 'END {print NR}')" = 1 ] \
	|| die "the checksum block is ambiguous - refusing to guess"

digest=$(printf '%s\n' "$row" | awk '{print $1}')
asset=$(printf '%s\n' "$row" | awk '{print $2}')

echo "downloading $asset"
curl -fL --retry 3 -o "$tmp/$asset" "$base/$asset" || die "download failed"

echo "verifying sha256"
if [ "$sha_tool" = sha256sum ]; then
	actual=$(sha256sum "$tmp/$asset" | awk '{print $1}')
else
	actual=$(shasum -a 256 "$tmp/$asset" | awk '{print $1}')
fi
[ "$actual" = "$digest" ] \
	|| die "sha256 mismatch for $asset (expected $digest, got $actual) - nothing installed"

mkdir "$tmp/x"
tar -xzf "$tmp/$asset" -C "$tmp/x" || die "cannot unpack $asset"

payload=$tmp/x
set -- "$tmp"/x/*
if [ $# -eq 1 ] && [ -d "$1" ]; then
	payload=$1
fi
[ -x "$payload/ytsumrizer" ] || die "the archive does not look like a ytsumrizer bundle"

mkdir -p "$HOME/.local/share" "$HOME/.local/bin"
stage=$(mktemp -d "$HOME/.local/share/.ytsumrizer-stage.XXXXXX")
aside=$stage/old
new=$stage/new
mv "$payload" "$new"
if [ -d "$target/config" ]; then
	mkdir -p "$new/config"
	cp -Rp "$target/config/." "$new/config/"
fi
if [ -e "$target" ] || [ -L "$target" ]; then
	mv "$target" "$aside"
fi
if ! mv "$new" "$target"; then
	if [ -e "$aside" ] || [ -L "$aside" ]; then
		mv "$aside" "$target" || true
	fi
	aside=
	die "cannot move the new tree into place - the previous install was restored"
fi
if [ -e "$aside" ] || [ -L "$aside" ]; then
	rm -rf "$aside"
fi
aside=

ln -sf "$target/ytsumrizer" "$link"

echo "installed $asset"
echo "  tree: $target"
echo "  link: $link"
if [ "$flavour" = -musl ] && ! command -v yt-dlp >/dev/null 2>&1; then
	echo "note: yt-dlp is not on PATH yet; on Alpine install it with:"
	echo "  apk add yt-dlp"
	echo "  (the Alpine package pulls ffmpeg and the JS runtime with it)"
fi
case :$PATH: in
	*:$HOME/.local/bin:*) ;;
	*) echo "note: $HOME/.local/bin is not on PATH yet; add this to your shell rc:"
	   echo '  export PATH="$HOME/.local/bin:$PATH"' ;;
esac
echo "run: ytsumrizer"
