#!/usr/bin/env bash
# Run each release archive in a fresh container. Only the archive is mounted.
set +x
set -Eeuo pipefail
# External commands (including Docker) may quote untrusted paths.
exec 3>&2 2>/dev/null
trap 'echo "SousARC deployment test failed" >&3' ERR

if [[ $# != 2 && $# != 3 ]]; then
  echo "Usage: test-installer.sh ALL.tar.gz SYSTEM_ALL.tar.gz [UPDATED_ALL.tar.gz]" >&3
  exit 2
fi
normal=$(realpath -- "$1")
system=$(realpath -- "$2")
updated=$(realpath -- "${3:-$normal}")
for archive in "$normal" "$system" "$updated"; do
  if [[ ! -f $archive || $archive == *','* || $archive == *'"'* ]]; then
    echo "Expected a regular archive with a Docker-compatible path" >&3
    exit 2
  fi
done

smoke() {
  local mode=$1 archive=$2
  local -a extra=()
  if [[ $mode == normal && $updated != "$normal" ]]; then
    extra+=(--mount "type=bind,src=$updated,dst=/opt/updated.tar.gz,readonly")
  fi
  echo "Testing $mode installer"
  docker run --rm -i --pull never --network none --memory 4g --memory-swap 4g \
    --mount "type=bind,src=$archive,dst=/opt/all.tar.gz,readonly" \
    "${extra[@]}" --user root --entrypoint /bin/bash postgres:18-trixie -s -- "$mode" >/dev/null <<'CONTAINER'
set -euo pipefail
test -f /.dockerenv
cd /tmp
mkdir unpack work
tar -xzf /opt/all.tar.gz -C unpack --no-same-owner
case $1 in
  normal)
    # The archive itself may be readable only by its owner.
    if [[ -f /opt/updated.tar.gz ]]; then
      mkdir unpack/new
      tar -xzf /opt/updated.tar.gz -C unpack/new --no-same-owner
    fi
    chown -R postgres:postgres unpack work
    runner=(runuser -u postgres --)
    ;;
  system)
    useradd -U -r sousarc-authority
    useradd -U -r sousarc-content
    runner=()
    ;;
  *) exit 2 ;;
esac
cd work
"${runner[@]}" /bin/bash -s -- "$1" <<'SMOKE'
set -euo pipefail
test -f /.dockerenv
mode=$1
if [[ $mode == system ]]; then
  test "$(id -u)" = 0
  dest=/
  base=
else
  test "$(id -u)" != 0
  dest=$PWD/installed
  base=$dest
fi

for tool in cargo rustc rustup git node npm wasm-pack gcc make; do
  if command -v "$tool" >/dev/null; then
    echo "Unexpected build tool: $tool" >&2
    exit 1
  fi
done
if [[ -f /sys/fs/cgroup/memory.max ]]; then
  limit=/sys/fs/cgroup/memory.max
  if [[ -f /sys/fs/cgroup/memory.swap.max ]]; then
    test "$(cat /sys/fs/cgroup/memory.swap.max)" = 0
  fi
  peak=/sys/fs/cgroup/memory.peak
  if [[ ! -f $peak ]]; then
    peak=/sys/fs/cgroup/memory.current
  fi
else
  limit=/sys/fs/cgroup/memory/memory.limit_in_bytes
  peak=/sys/fs/cgroup/memory/memory.max_usage_in_bytes
fi
test "$(cat "$limit")" = 4294967296

installer=/tmp/unpack/sousarc-installer/sousarc-installer
payload=/tmp/unpack/sousarc-installer/payload
share=$base/usr/share/sousarc
etc=$base/etc/sousarc
data=$base/var/lib/sousarc
viewer=$base/usr/bin/sousarc-logs
viewer_files=("$viewer" "$share/info/build-info-logs.json" "$share/info/manifest-logs.json" "$share/info/manifest-logs.json.sig")
test -x "$installer"
"$installer" --help

refuse() {
  local status=0
  "$@" >refusal.log 2>&1 || status=$?
  if (( status == 0 || status >= 126 )); then
    echo "Expected a clean refusal, got $status" >&2
    exit 1
  fi
}

verify() {
  "$installer" verify --dest "$dest"
  "$installer" check config "$dest"
  "$installer" check ssdf --dest "$dest"
  "$installer" check startup --dest "$dest"
}

check_viewer() {
  test -x "$viewer"
  cmp -s "$payload/usr/bin/sousarc-logs" "$viewer"
  cmp -s "$payload/usr/share/sousarc/info/build-info-logs.json" "${viewer_files[1]}"
  test "$(stat -c %a "$viewer")" = 755
  for file in "${viewer_files[@]:1}"; do
    test "$(stat -c %a "$file")" = 644
  done
  "$viewer" --version | grep -Eq '^sousarc-logs [0-9]+\.[0-9]+\.[0-9]+$'
  "$viewer" --help | grep -q 'JSONL v1'
  refuse "$viewer" --root /tmp
}

viewer_inodes() {
  if [[ -e $viewer ]]; then
    stat -c '%d:%i %n' "${viewer_files[@]}"
  fi
}

check_viewer_update() {
  viewer_inodes >viewer.after
  # A previous release may leave Content without JSONL until its own update.
  if [[ -e $payload/usr/bin/sousarc-logs ]] &&
      grep -Eq '"log_schema_version"[[:space:]]*:[[:space:]]*[0-9]' "$share/info/build-info-content.json"; then
    check_viewer
    "$installer" verify --dest "$dest" --with-logs
    if grep -Fqxf viewer.before viewer.after; then exit 1; fi
  else
    cmp -s viewer.before viewer.after
  fi
  mv viewer.after viewer.before
}

"$installer" deploy --dest "$dest" --internal-tls generate --public-https generate
verify
if [[ -e $payload/usr/bin/sousarc-logs ]]; then
  check_viewer
  "$installer" verify --dest "$dest" --with-logs
  mkdir missing-viewer
  for file in "${viewer_files[@]}"; do mv "$file" missing-viewer/; done
  refuse "$installer" verify --dest "$dest" --with-logs
  for file in "${viewer_files[@]}"; do mv "missing-viewer/${file##*/}" "$file"; done
  rmdir missing-viewer
else
  test ! -e "$viewer"
fi
viewer_inodes >viewer.before
for role in authority content; do
  exe=$base/usr/bin/sousarc-$role-server
  cmp -s "$payload/usr/bin/sousarc-$role-server" "$exe"
  "$exe" --build-info | cmp -s - "$share/info/build-info-$role.json"
  # A local edit must survive every update byte for byte.
  printf '\n# installer smoke\n' >>"$etc/$role/$role-server.toml"
done
printf 'original image\n' >"$data/authority/images/marker"
sha256sum "$etc"/*/*-server.toml "$etc"/*/tls/* \
  "$share"/keys/{private,public}/* "$share"/keys/*/{private,public}/* \
  "$data/authority/images/marker" >preserved

request() {
  printf 'GET %s HTTP/1.1\r\nHost: localhost:8443\r\nConnection: close\r\n\r\n' "$1" |
    timeout 4 openssl s_client -connect 127.0.0.1:8443 -servername localhost \
      -CAfile "$etc/content/tls/public-ca.pem" -verify_return_error \
      -verify_hostname localhost -quiet -ignore_unexpected_eof >response 2>tls.log &&
    head -n1 response | grep -Eq "^HTTP/1\\.[01] $2 "
}

stop_servers() {
  kill "$authority_pid" "$content_pid" 2>/dev/null || true
  wait "$authority_pid" "$content_pid" 2>/dev/null || true
}

start_and_probe() {
  local mount=${1:-}
  if [[ $mode == system ]]; then
    runuser -u sousarc-authority -- /usr/bin/sousarc-authority-server serve >authority.log 2>&1 &
    authority_pid=$!
    runuser -u sousarc-content -- /usr/bin/sousarc-content-server >content.log 2>&1 &
    content_pid=$!
  else
    "$base/usr/bin/sousarc-authority-server" serve --sousarc-root-dir "$dest" >authority.log 2>&1 &
    authority_pid=$!
    "$base/usr/bin/sousarc-content-server" --sousarc-root-dir "$dest" >content.log 2>&1 &
    content_pid=$!
  fi
  trap stop_servers EXIT
  for _ in {1..80}; do
    kill -0 "$authority_pid" "$content_pid" 2>/dev/null || break
    if request "$mount/api/v1/auth/me" 401 && request "$mount/" 200; then
      if [[ -n $mount ]]; then
        request "$mount" 308
        grep -iq "^location: $mount/" response
        request /api/v1/auth/me 404
        request / 404
        request "/.well-known/oauth-authorization-server$mount" 200
      fi
      stop_servers
      trap - EXIT
      return
    fi
    sleep 0.25
  done
  echo "Server or TLS test failed" >&2
  exit 1
}

# Populate the real databases before checking that updates preserve them.
start_and_probe
for role in authority content; do
  db=$data/$role/db
  test -n "$(find "$db" -type f -print -quit)"
  find "$db" -type f -exec sha256sum {} + >>preserved
  if [[ -e $viewer ]]; then
    logs=$base/var/log/sousarc/$role
    test -d "$logs"
    test -d "$data/$role/log-state"
    find "$logs" "$data/$role/log-state" -type f -exec sha256sum {} + >>preserved
  fi
done
if [[ -e $viewer ]]; then
  test -d "$data/authority/log-admin/used"
  test ! -e "$data/content/log-admin"
  find "$data/authority/log-keys" -type f -exec sha256sum {} + >>preserved
fi

check_preserved() {
  verify
  sha256sum --check --quiet preserved
}

# Optionally upgrade from a previous build using only the new package.
if [[ -d /tmp/unpack/new ]]; then
  installer=/tmp/unpack/new/sousarc-installer/sousarc-installer
  payload=/tmp/unpack/new/sousarc-installer/payload
  for role in authority content; do
    ! cmp -s "$base/usr/bin/sousarc-$role-server" "$payload/usr/bin/sousarc-$role-server" || exit 1
  done
fi
digest=$(sha256sum "$payload/sousarc-bundle.json")
digest=${digest%% *}

# Check the whole payload even when only the other service is selected.
refuse "$installer" update --on-conflict overwrite authority --dest "$dest" --from "$payload" --sha256 "${digest//?/0}"
file=$payload/usr/share/sousarc/info/build-info-authority.json
cp "$file" original
printf 'tampered' >>"$file"
refuse "$installer" update --on-conflict overwrite content --dest "$dest"
cp original "$file"
if [[ -e $payload/usr/bin/sousarc-logs ]]; then
  mv "$payload/usr/bin/sousarc-logs" saved-viewer
  refuse "$installer" update --on-conflict overwrite authority --dest "$dest"
  mv saved-viewer "$payload/usr/bin/sousarc-logs"
fi
check_preserved

# A signed installation must also be verifiable without its payload.
mv "$payload" saved-payload
file=$share/info/build-info-authority.json
cp "$file" installed-original
printf 'tampered' >>"$file"
refuse "$installer" verify --dest "$dest"
cp installed-original "$file"
if [[ -e $viewer ]]; then
  for file in "${viewer_files[@]}"; do
    cp "$file" installed-original
    printf 'tampered' >>"$file"
    refuse "$installer" verify --dest "$dest"
    cp installed-original "$file"
  done
  chmod 0777 "$viewer"
  refuse "$installer" verify --dest "$dest"
  chmod 0755 "$viewer"
fi
check_preserved
mv saved-payload "$payload"

# Compare inodes even if the two builds have identical file contents.
artifacts() {
  local role=$1
  local files=("$base/usr/bin/sousarc-$role-server" "$share/info/manifest-$role.json")
  if [[ $role == content ]]; then
    files+=("$share/frontend/index.html")
  fi
  stat -c '%d:%i %n' "${files[@]}"
}
for target in authority content all; do
  for role in authority content; do
    artifacts "$role" >"$role.before"
  done
  if [[ $target == content ]]; then
    "$installer" update --on-conflict overwrite content --dest "$dest"
  else
    "$installer" update --on-conflict overwrite "$target" --dest "$dest" --from "$payload" --sha256 "$digest"
  fi
  check_preserved
  check_viewer_update
  for role in authority content; do
    artifacts "$role" >"$role.after"
    if [[ $target == all || $target == "$role" ]]; then
      cmp -s "$payload/usr/bin/sousarc-$role-server" "$base/usr/bin/sousarc-$role-server"
      "$base/usr/bin/sousarc-$role-server" --build-info | cmp -s - "$share/info/build-info-$role.json"
      if grep -Fqxf "$role.before" "$role.after"; then
        echo "$target update left a $role artifact in place" >&2
        exit 1
      fi
    else
      cmp -s "$role.before" "$role.after"
    fi
  done
done
if [[ -e $payload/usr/bin/sousarc-logs ]]; then
  artifacts content >content.before
  "$installer" update --on-conflict overwrite authority --with-logs --dest "$dest" --from "$payload" --sha256 "$digest"
  check_preserved
  check_viewer_update
  artifacts content >content.after
  cmp -s content.before content.after
  # Simulate an existing two-server installation without the shared tool.
  mkdir previous-viewer
  for file in "${viewer_files[@]}"; do mv "$file" previous-viewer/; done
  "$installer" update --on-conflict overwrite --dest "$dest"
  check_preserved
  check_viewer_update
fi
start_and_probe

# Switch the upgraded deployment to a mount. A partial change must fail
# both preflights and unattended updates without altering either TOML.
mount=/apps/arc
sha256sum "$etc"/*/*-server.toml >root-config
sed -i "/^\[content\]/a public_url = \"https://localhost:8443$mount/\"" "$etc/content/content-server.toml"
sha256sum "$etc"/*/*-server.toml >partial
refuse "$installer" check config "$dest"
refuse "$installer" check startup --dest "$dest"
refuse "$installer" update --on-conflict overwrite all --dest "$dest"
sha256sum --check --quiet partial
sed -i "/^\[auth\]/a public_path = \"$mount\"" "$etc/authority/authority-server.toml"
sha256sum "$etc"/*/*-server.toml >mounted
verify
"$installer" update --on-conflict overwrite all --dest "$dest"
check_viewer_update
sha256sum --check --quiet mounted
verify
start_and_probe "$mount"

# Restore the original root deployment with the same signed binaries and Web.
sed -i '/^public_url = /d' "$etc/content/content-server.toml"
sed -i '/^public_path = /d' "$etc/authority/authority-server.toml"
sha256sum --check --quiet root-config
verify
start_and_probe
usage=$(cat "$peak")
test "$usage" -gt 0
test "$usage" -le 4294967296
echo "$mode installer passed ($peak = $usage bytes, limit 4 GiB)"
SMOKE
CONTAINER
  echo "$mode installer verified within 4 GiB"
}

smoke normal "$normal"
smoke system "$system"
