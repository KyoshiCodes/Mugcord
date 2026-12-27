#!/usr/bin/env bash
# Give the installers their release names. cargo-packager names the NSIS .exe and the .deb after the
# main binary (mugcord-installer_<version>_x64-setup.exe, mugcord-installer_<version>_amd64.deb)
# and cargo-generate-rpm writes mugcord-<version>-1.x86_64.rpm; users get Mugcord_<version>_...
# like the .dmg, which already uses the product name. The updater looks for exactly these names
# (`phoecord_installer::update::asset_name`). Run after packaging; idempotent.
# Usage: bash scripts/package/name-files.sh [dir]   (default: target/packages)
set -euo pipefail
cd "${1:-target/packages}"
shopt -s nullglob
for f in mugcord-installer_*.exe mugcord-installer_*.dmg mugcord-installer_*.deb; do
  mv -f -- "$f" "Mugcord_${f#mugcord-installer_}"
  echo "Mugcord_${f#mugcord-installer_}"
done
for f in mugcord-*.x86_64.rpm phoecord-*.x86_64.rpm mugcord-installer-*.x86_64.rpm phoecord-installer-*.x86_64.rpm; do
  v=${f#mugcord-installer-}
  v=${v#phoecord-installer-}
  v=${v#mugcord-}
  v=${v#phoecord-}
  v=${v%-*.x86_64.rpm}
  mv -f -- "$f" "Mugcord_${v}_x86_64.rpm"
  echo "Mugcord_${v}_x86_64.rpm"
done
