#!/bin/sh
# Disk free: free space on the startup disk, in the menu bar (decimal GB, as Finder shows it).
# SPDX-License-Identifier: GPL-3.0-or-later
# On APFS the user data lives on the Data volume; / is the sealed system snapshot.
vol=/System/Volumes/Data
[ -d "$vol" ] || vol=/
df -k "$vol" | awk 'NR == 2 {
  total = $2 * 1024 / 1e9; free = $4 * 1024 / 1e9; used = (total - free) / total * 100
  printf "%.0f GB free%s\n---\n", free, (free < 10 ? " | color=#e5534b" : "")
  printf "Startup disk: %.0f of %.0f GB free\n", free, total
  printf "%.0f%% used\n", used
}'
