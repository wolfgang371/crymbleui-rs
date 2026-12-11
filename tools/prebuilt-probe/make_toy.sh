#!/usr/bin/env bash
# PROBE ONLY (.github/workflows/prebuilt-probe.yml): a user's first project, made from the repository's crate as it is.
#
#   make_toy.sh <repository> <work-dir>
#
# <work>/crate/  a COPY of rust/crymbleui in a workspace of its own (rust/Cargo.toml with the crate as its only member:
#                the other member, ports, is the repository's dev-only one), its build script given the probe's
#                link-description branch (probe_link.rs; it acts only when PHASE0_LINK_DESC is set). The repository's
#                own files are never changed: the plan's phase 2 writes that branch into the crate for real.
# <work>/app/    a fresh `cargo new` program depending on the copy by path, with the crate's own headless test
#                (tests/headless.rs, public API only) as its test: what a user's project holds once crymbleui is added.
# Plain POSIX tools only (cp, sed, awk): it runs in a bare container and in Git's bash on Windows alike.
set -euo pipefail
[ $# -eq 2 ] || { echo "usage: make_toy.sh <repository> <work-dir>" >&2; exit 2; }
repo=$(cd "$1" && pwd)
work=$2
rm -rf "$work/crate" "$work/app"
mkdir -p "$work/crate"
cp -R "$repo/rust/crymbleui" "$work/crate/crymbleui"
cp "$repo/tools/prebuilt-probe/probe_link.rs" "$work/crate/crymbleui/probe_link.rs"

# the workspace: the repository's, with the crate as its only member (the crate inherits version, edition, licence)
sed 's/^members = \["crymbleui", "ports"\]$/members = ["crymbleui"]/' "$repo/rust/Cargo.toml" > "$work/crate/Cargo.toml"
grep -qx 'members = \["crymbleui"\]' "$work/crate/Cargo.toml" ||
  { echo "make_toy: rust/Cargo.toml's members line is not the expected one:"; grep -n members "$repo/rust/Cargo.toml"; exit 1; }

# the build script: the module declared beside msvc_link, and the description tried first in `link`. Each anchor must
# be there exactly once, or the copy would silently link the crate's own way
b=$work/crate/crymbleui/build.rs
awk '
  { print }
  $0 == "mod msvc_link;" { print "#[path = \"probe_link.rs\"]"; print "mod probe_link;"; m++ }
  $0 == "fn link(dir: &Path, out: &Path) {" { print "    if probe_link::link(dir) {"; print "        return;"; print "    }"; f++ }
  END { if (m != 1 || f != 1) { print "make_toy: anchors in build.rs: mod msvc_link " m ", fn link " f > "/dev/stderr"; exit 1 } }
' "$b" > "$b.probe"
mv "$b.probe" "$b"

# the user's program: `cargo new`, the dependency, the crate's headless test
(cd "$work" && cargo new --vcs none --bin --name probe_app app)
[ "$(tail -n 1 "$work/app/Cargo.toml")" = "[dependencies]" ] ||
  { echo "make_toy: cargo new's manifest does not end with [dependencies]:"; cat "$work/app/Cargo.toml"; exit 1; }
printf 'crymbleui = { path = "../crate/crymbleui" }\n' >> "$work/app/Cargo.toml"
mkdir -p "$work/app/tests"
cp "$repo/rust/crymbleui/tests/headless.rs" "$work/app/tests/headless.rs"
echo "make_toy: $work/crate (the crate's copy, build script with the probe's branch) and $work/app (the program)"
