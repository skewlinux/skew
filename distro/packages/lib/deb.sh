# Shared helpers for distro/packages/<name>/build-deb.sh. Sourced, never run.
#
# Compiled packages (arch "any") must link against Debian 13 libraries, so their
# build-deb.sh calls skew_require_trixie first. SKEW_PKG_ALLOW_HOST=1 lifts that
# for structure tests only: the resulting .deb is labelled as such and must
# never be published.

# skew_require_trixie: exit unless running on Debian 13 (trixie), or warn and
# continue when SKEW_PKG_ALLOW_HOST=1.
skew_require_trixie() {
  local id codename pretty
  read -r id codename pretty < <(. /etc/os-release && printf '%s %s %s\n' "$ID" "${VERSION_CODENAME:-}" "${PRETTY_NAME:-unknown}")
  if [ "$id" = debian ] && [ "$codename" = trixie ]; then
    return 0
  fi
  if [ "${SKEW_PKG_ALLOW_HOST:-0}" = 1 ]; then
    echo "WARNING: building on $pretty, not Debian 13 (trixie). SKEW_PKG_ALLOW_HOST=1 is set:" >&2
    echo "WARNING: this .deb links against the host's libraries. Structure testing only, never release it." >&2
    return 0
  fi
  echo "refusing to build: this package must be built on Debian 13 (trixie), found $pretty." >&2
  echo "Use distro/packages/build-in-trixie.sh, or set SKEW_PKG_ALLOW_HOST=1 for a structure-test build." >&2
  exit 1
}

# skew_shlibs_depends <package> <binary>...: print the shlibs:Depends value that
# dpkg-shlibdeps derives for the binaries (empty for static binaries).
skew_shlibs_depends() {
  local pkg=$1 scratch out line
  shift
  local -a eargs=()
  local bin
  for bin in "$@"; do eargs+=("-e$bin"); done
  scratch=$(mktemp -d)
  mkdir "$scratch/debian"
  printf 'Source: %s\n\nPackage: %s\nArchitecture: any\nDescription: scratch package for shlibs\n .\n' \
    "$pkg" "$pkg" > "$scratch/debian/control"
  out=$(cd "$scratch" && dpkg-shlibdeps -O "${eargs[@]}") || { rm -rf "$scratch"; echo "dpkg-shlibdeps failed for $pkg" >&2; return 1; }
  rm -rf "$scratch"
  line=$(printf '%s\n' "$out" | sed -n 's/^shlibs:Depends=//p')
  printf '%s\n' "$line"
}

# skew_join_depends <entry>...: comma-join the non-empty entries.
skew_join_depends() {
  local out="" entry
  for entry in "$@"; do
    [ -n "$entry" ] || continue
    out=${out:+$out, }$entry
  done
  printf '%s' "$out"
}

# skew_render_control <template> <dest> <version> <architecture> <depends>
skew_render_control() {
  sed -e "s/@VERSION@/$3/" -e "s/@ARCH@/$4/" -e "s|@DEPENDS@|$5|" "$1" > "$2"
  if grep -q '@[A-Z]*@' "$2"; then
    echo "unfilled placeholder in $2" >&2
    return 1
  fi
}

# skew_fix_modes <package root>: directories 755, files 644. Callers make the
# /usr/bin entries 755 themselves.
skew_fix_modes() {
  find "$1/usr" -type d -exec chmod 755 {} +
  find "$1/usr" -type f -exec chmod 644 {} +
}

# skew_build_deb <package root> <outdir> <name_version_arch>: build with root
# ownership and print the .deb path.
skew_build_deb() {
  local deb="$2/$3.deb"
  mkdir -p "$2"
  # mktemp and restrictive umasks can leave these directories private.
  chmod 755 "$1" "$1/DEBIAN"
  chmod 644 "$1/DEBIAN/control"
  dpkg-deb --root-owner-group --build "$1" "$deb" >/dev/null
  echo "$deb"
}
