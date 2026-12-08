#!/bin/sh
# ytsumrizer uninstaller for the macOS pkg install.
# Removes the application tree, the PATH symlink and the package receipt.
set -eu
ident=com.github.chezhenkie.ytsumrizer
if [ "$(id -u)" -ne 0 ]; then
  echo "run with administrative rights: sudo /usr/local/ytsumrizer/uninstall-macos.sh" >&2
  exit 1
fi
rm -f /usr/local/bin/ytsumrizer
rm -rf /usr/local/ytsumrizer
pkgutil --forget "$ident" >/dev/null 2>&1 || true
echo "ytsumrizer removed"
