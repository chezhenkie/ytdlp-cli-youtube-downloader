#!/bin/sh
# pkg postinstall for ytsumrizer: make the installed tree usable by the
# person at the Mac. ytsumrizer keeps its settings and its updated yt-dlp
# inside its own folder (the app-data-in-tree layout), so a root-owned
# tree would break settings saves and yt-dlp -U. Ownership: the console
# user owns the tree; admin group can replace files as a fallback.
# Group-write is kept only where the running user needs it: directories
# (so settings.json and updates can be created) and the config/ area.
# Every executable stays owner-writable only, so an admin-group member
# cannot replace code the console user later executes. A failed chgrp or
# chown fails the pkg instead of reporting a successful install.
set -eu
tree=/usr/local/ytsumrizer
chgrp -R admin "$tree"
find "$tree" -type d -exec chmod g+w {} +
if [ -d "$tree/config" ]; then
  find "$tree/config" -type f -exec chmod g+w {} +
fi
find "$tree" -type f -perm -100 -exec chmod g-w {} +
owner=$(stat -f %Su /dev/console 2>/dev/null || true)
case "$owner" in
  ""|root|loginwindow|_mbsetupuser) ;;
  *) chown -R "$owner" "$tree" ;;
esac
exit 0
