#!/bin/sh
# ytsumrizer uninstaller for the macOS pkg install.
# Removes the application tree, the PATH symlink and the package receipt.
set -eu
ident=com.github.chezhenkie.ytsumrizer
if [ "$(id -u)" -ne 0 ]; then
  echo "run with administrative rights: sudo /usr/local/ytsumrizer/uninstall-macos.sh" >&2
  exit 1
fi
link=/usr/local/bin/ytsumrizer
target=/usr/local/ytsumrizer
if [ -L "$link" ]; then
  # the pkg link is relative (../ytsumrizer/ytsumrizer from /usr/local/bin);
  # an absolute target under the tree names the same link
  case $(readlink "$link") in
    "$target"/*|"$target"|"../ytsumrizer"/*)
      rm -f "$link"; echo "removed $link"
      ;;
    *)
      echo "leaving $link - it is not this installation's link (points to $(readlink "$link"))"
      ;;
  esac
elif [ -e "$link" ]; then
  echo "leaving $link - it is not this installation's link"
fi
echo "Uninstalling removes the settings file in the install folder (config/settings.json) along with the program."
rm -rf "$target"
if ! pkgutil --forget "$ident" >/dev/null 2>&1; then
  echo "warning: could not forget the package receipt $ident - remove it with: sudo pkgutil --forget $ident"
fi
echo "ytsumrizer removed"
