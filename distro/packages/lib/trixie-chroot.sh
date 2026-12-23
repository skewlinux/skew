# Shared helper for the Debian 13 (trixie) build chroot. Sourced, never run.
#
# skew_ensure_trixie_chroot <chroot> <mirror> <keyring>: create the debootstrap
# trixie chroot on first use and reuse it afterwards. Refuses a chroot that is
# not Debian 13. Used by build-in-trixie.sh (packages) and iso/build-iso.sh.
skew_ensure_trixie_chroot() {
  local chroot=$1 mirror=$2 keyring=$3
  if [ ! -f "$chroot/etc/debian_version" ]; then
    mkdir -p "$chroot"
    debootstrap --variant=minbase --keyring="$keyring" --force-check-gpg \
      --include=ca-certificates trixie "$chroot" "$mirror"
  else
    echo "reusing chroot $chroot"
  fi
  [ "$(cut -d. -f1 "$chroot/etc/debian_version" 2>/dev/null)" -ge 13 ] || { echo "$chroot is not Debian 13"; return 1; }
}

# skew_mount_chroot <chroot> [bind-src:bind-dst ...]: proc, sys and dev (rbind)
# plus the given binds. Appends the mount points to the caller's array
# MOUNTED (declare MOUNTED=() first); unmount them with skew_unmount_chroot.
skew_mount_chroot() {
  local chroot=$1 pair
  shift
  for m in proc sys dev; do
    mount --rbind "/$m" "$chroot/$m"; MOUNTED+=("$chroot/$m")
  done
  for pair in "$@"; do
    mount --bind "${pair%%:*}" "$chroot/${pair#*:}"; MOUNTED+=("$chroot/${pair#*:}")
  done
}

skew_unmount_chroot() {
  local i
  for ((i=${#MOUNTED[@]}-1; i>=0; i--)); do umount -l "${MOUNTED[i]}" || true; done
  MOUNTED=()
}
