#!/bin/bash
# npm tarballs cannot hold symlinks, so the Mac Catalyst slice of every xcframework installed
# from npm loses its versioned layout (Versions/Current -> A, top-level links into it) and
# Xcode cannot find the framework binary. Rebuild that layout in place.
#
# Usage: scripts/repair-catalyst-frameworks.sh [dir...]   (default: node_modules)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

find "${@:-node_modules}" -type d -path '*maccatalyst*' -name '*.framework' -prune | while read -r fw; do
	[ -d "$fw/Versions/A" ] && [ ! -L "$fw/Versions/Current" ] || continue
	rm -rf "$fw/Versions/Current"
	ln -s A "$fw/Versions/Current"
	for entry in "$fw/Versions/A"/*; do
		name="$(basename "$entry")"
		rm -rf "${fw:?}/$name"
		ln -s "Versions/Current/$name" "$fw/$name"
	done
	echo "repaired $fw"
done
