#!/usr/bin/env bash
# Exercise both checkout and release layouts in disposable homes.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
INSTALL="$HERE/../install.sh"
plist="Library/LaunchAgents/io.gamov.lcars.ops.plist"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
failures=0

check() {
  local desc="$1"
  shift
  if "$@"; then echo "ok   $desc"; else echo "FAIL $desc" >&2; failures=$((failures + 1)); fi
}

run_installer() {
  rc=0
  out="$(bash "$@" 2>&1)" || rc=$?
}

excludes() { [[ "$1" != *"$2"* ]]; }

export HOME="$tmp/default"
mkdir -p "$HOME" "$tmp/shim" "$tmp/release"
binary="$tmp/ops"
cat > "$binary" <<'EOF'
#!/bin/sh
[ "$1" = "--print-default-config" ] || exit 1
printf '[[sessions]]\nname = "local"\nsource = "rex"\n'
EOF
# Record every attempted launch, even if the installer discards the error.
export LAUNCH_MARKER="$tmp/launched"
cat > "$tmp/shim/launchctl" <<'EOF'
#!/bin/sh
touch "$LAUNCH_MARKER"
exit 99
EOF
chmod +x "$binary" "$tmp/shim/launchctl"
export PATH="$tmp/shim:$PATH"

home="$tmp/test home"
xattr -w com.apple.quarantine "0083;00000000;Safari;" "$binary"
previous_umask=$(umask)
umask 002
run_installer "$INSTALL" --home "$home" --binary "$binary"
umask "$previous_umask"
check "installer exits 0" test "$rc" -eq 0
check "binary installed" test -x "$home/.local/bin/ops"
check "config written" grep -Fq 'name = "local"' "$home/.config/ops/ops.toml"
check "plist rendered with the home path" grep -Fq "$home/.local/bin/ops" "$home/$plist"
rendered="$(cat "$home/$plist")"
check "plist has no placeholder left" excludes "$rendered" __HOME__
check "plist is valid" plutil -lint "$home/$plist"
check "plist is 0644 regardless of umask" test "$(stat -f %Lp "$home/$plist")" = 644
check "log dir exists" test -d "$home/Library/Logs/lcars"
attrs="$(xattr "$home/.local/bin/ops")"
check "quarantine flag removed from the installed binary" excludes "$attrs" com.apple.quarantine
check "output tells how to start" grep -Fq 'launchctl bootstrap' <<< "$out"

echo '# edited' >> "$home/.config/ops/ops.toml"
run_installer "$INSTALL" --home "$home" --binary "$binary"
check "second run exits 0" test "$rc" -eq 0
check "existing config kept" grep -Fq '# edited' "$home/.config/ops/ops.toml"
check "second run reports kept config" grep -Fq 'kept existing' <<< "$out"

# A release download has no source tree. Give the override a distinct value.
rel="$tmp/release"
template=io.gamov.lcars.ops.plist.template
cp "$INSTALL" "$HERE/../../packages/ops/launchd/$template" "$rel/"
bash "$rel/install.sh" --home "$tmp/adjacent" --binary "$binary" >/dev/null
check "release uses adjacent template" grep -Fq "$tmp/adjacent/.local/bin/ops" "$tmp/adjacent/$plist"
sed 's/ops=info/ops=debug/' "$rel/$template" > "$tmp/custom.template"
bash "$rel/install.sh" --home "$tmp/custom" --binary "$binary" --plist-template "$tmp/custom.template" >/dev/null
check "explicit template overrides adjacent template" grep -Fq 'ops=debug' "$tmp/custom/$plist"
check "custom plist contains the home path" grep -Fq "$tmp/custom/.local/bin/ops" "$tmp/custom/$plist"
run_installer "$INSTALL" --home "$tmp/missing" --binary "$binary" --plist-template "$tmp/no.template"
check "missing template exits 1" test "$rc" -eq 1
check "missing template names the option" grep -Fq -- '--plist-template' <<< "$out"

bash "$INSTALL" --home "$tmp/no-plist" --binary "$binary" --no-plist >/dev/null
check "no-plist still installs the binary" test -x "$tmp/no-plist/.local/bin/ops"
check "no-plist leaves no plist" test ! -e "$tmp/no-plist/$plist"
run_installer "$INSTALL" --home "$tmp/no-ops" --binary "$tmp/absent"
check "missing binary exits 1" test "$rc" -eq 1
check "missing binary names the build command" grep -Fq 'cargo build --release' <<< "$out"
check "launchctl was not invoked" test ! -e "$LAUNCH_MARKER"

[ "$failures" -eq 0 ]
