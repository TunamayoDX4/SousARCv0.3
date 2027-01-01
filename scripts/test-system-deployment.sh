#!/usr/bin/env bash
# Test real Linux ownership, service isolation, upgrades and default-root startup.
# Only the disposable container installs to /. Never mount host system directories.
set +x
set -Eeuo pipefail
# External commands (including Docker) may quote untrusted paths.
exec 3>&2 2>/dev/null
trap 'echo "SousARC deployment test failed" >&3' ERR

if [[ $# != 4 ]]; then
  echo "Usage: test-system-deployment.sh XTASK AUTHORITY_BUNDLE CONTENT_BUNDLE ALL_BUNDLE" >&3
  exit 2
fi
xtask=$(realpath -- "$1")
authority=$(realpath -- "$2")
content=$(realpath -- "$3")
all=$(realpath -- "$4")
test -x "$xtask"
for bundle in "$authority" "$content" "$all"; do
  test -f "$bundle/sousarc-bundle.json"
done

cd -- "$(dirname "$0")/.."
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
"$xtask" dev-certs "$scratch/tls" >/dev/null
docker run --rm --network none --pull never -i \
  -v "$xtask:/opt/xtask:ro" -v "$authority:/opt/authority:ro" \
  -v "$content:/opt/content:ro" -v "$all:/opt/all:ro" \
  -v "$scratch/tls:/opt/tls:ro" --entrypoint /bin/bash \
  postgres:18-trixie -s >/dev/null <<'CONTAINER'
set -euo pipefail
test -f /.dockerenv
cd /tmp || exit 1
xtask=/opt/xtask
check_denied() {
  if "$@" >/tmp/refusal.log 2>&1; then
    echo "Expected refusal" >&2
    exit 1
  fi
}
apply() {
  local action=$1 bundle=$2
  shift 2
  "$xtask" "$action" --on-conflict overwrite --dest / --from "/opt/$bundle" --sha256 "$(sha256sum "/opt/$bundle/sousarc-bundle.json" | cut -d ' ' -f 1)" "$@"
}
viewer=/usr/bin/sousarc-logs
viewer_files=("$viewer" /usr/share/sousarc/info/{build-info-logs.json,manifest-logs.json,manifest-logs.json.sig})
viewer_inodes() {
  if [[ -e $viewer ]]; then
    stat -c '%d:%i %n' "${viewer_files[@]}"
  fi
}
# The index is pinned locally for the test only. Production takes the digest
# from the builder over a trusted channel independent of the supplied files.
check_denied "$xtask" deploy --dest / --from /opt/all --sha256 deadbeef
check_denied "$xtask" deploy --dest / --from /opt/all
check_denied "$xtask" deploy --dest /
test ! -e /usr/share/sousarc
test ! -e /usr/bin/sousarc-authority-server
useradd -U -r sousarc-authority
check_denied runuser -u sousarc-authority -- "$xtask" deploy --dest / --from /opt/all
apply deploy authority
"$xtask" verify --dest /
if [[ -e /opt/authority/usr/bin/sousarc-logs ]]; then
  "$xtask" verify --dest / --with-logs
  test "$(stat -c '%a %U:%G' "$viewer")" = '755 root:root'
  for file in "${viewer_files[@]:1}"; do
    test "$(stat -c '%a %U:%G' "$file")" = '644 root:root'
  done
  cmp -s "$viewer" /opt/authority/usr/bin/sousarc-logs
  runuser -u sousarc-authority -- "$viewer" --version | grep -q '^sousarc-logs '
  check_denied runuser -u sousarc-authority -- test -w "$viewer"
  chown sousarc-authority "$viewer"
  check_denied "$xtask" verify --dest /
  chown root "$viewer"
else
  test ! -e "$viewer"
fi
viewer_inodes >viewer.before
test ! -e /etc/sousarc/content
test ! -e /usr/bin/sousarc-content-server
runuser -u sousarc-authority -- touch /var/lib/sousarc/authority/images/marker
key=/usr/share/sousarc/keys/private/signature-priv.pem
sha256sum "$key" >original
useradd -U -r sousarc-content
apply deploy content
viewer_inodes >viewer.after
cmp -s viewer.before viewer.after
"$xtask" verify --dest /
"$xtask" check config /
"$xtask" check ssdf --dest /
# The bundle contains no TLS credentials. Static config is valid, but neither
# service has the complete startup configuration yet.
check_denied "$xtask" check startup --dest /
grep -q 'authority.cert' /tmp/refusal.log
sha256sum --check --quiet original
for role in authority content; do
  etc=/etc/sousarc/$role
  principal=sousarc-$role
  exe=/usr/bin/$principal-server
  cfg=$etc/$role-server.toml
  test "$(stat -c '%a %U:%G' "$cfg")" = "640 root:$principal"
  test "$(stat -c '%a %U:%G' "$etc")" = "750 root:$principal"
  test "$(stat -c '%a %U:%G' "$exe")" = '755 root:root'
  test "$(stat -c '%a %U:%G' "$key")" = '400 root:root'
  for dir in lib log cache; do
    test "$(stat -c '%a %U:%G' /var/$dir/sousarc/$role)" = "700 $principal:$principal"
  done
  if [[ $role == authority ]]; then
    certs=(authority.pem authority.key client-ca.pem)
  else
    certs=(web.pem web.key authority-ca.pem client.pem client.key public-ca.pem)
  fi
  for cert in "${certs[@]}"; do
    install -o root -g "$principal" -m 0640 "/opt/tls/$cert" "$etc/tls/"
  done
  sha256sum "$cfg" "$etc"/tls/* /usr/share/sousarc/keys/$role/private/* >>original
  runuser -u "$principal" -- test -r "$cfg"
  check_denied runuser -u "$principal" -- test -w "$cfg"
  check_denied runuser -u "$principal" -- test -r "$key"
  check_denied runuser -u "$principal" -- test -r /usr/share/sousarc/keys/$role/private/*.pem
  runuser -u "$principal" -- "$exe" --build-info | cmp - /usr/share/sousarc/info/build-info-$role.json
done
check_denied runuser -u sousarc-content -- test -r /etc/sousarc/authority/authority-server.toml
check_denied runuser -u sousarc-authority -- test -r /etc/sousarc/content/content-server.toml
check_denied /usr/bin/sousarc-authority-server serve
check_denied runuser -u sousarc-authority -- /usr/bin/sousarc-content-server
check_denied "$xtask" deploy --dest / --from /opt/all
cp -R /opt/all /tmp/changed
printf 'invalid' >> /tmp/changed/usr/share/sousarc/info/build-info-authority.json
check_denied "$xtask" update --dest / --from /tmp/changed
"$xtask" verify --dest /
# Delegate Content only. The service does not belong to the reader
# group, and the reader must not gain access to the service account.
logs=/var/log/sousarc
if [[ -x /opt/all/usr/bin/sousarc-logs ]]; then
  useradd -U -r sousarc-observer
  observer=(runuser -u sousarc-observer --)
  check_denied "${observer[@]}" test -x "$logs/content"
  chgrp sousarc-observer "$logs/content"
  chmod 2770 "$logs/content"
  check_denied "$xtask" verify --dest /
  chmod 2750 "$logs/content"
  "$xtask" verify --dest /
fi
apply update all
viewer_inodes >viewer.after
if [[ -e /opt/all/usr/bin/sousarc-logs ]]; then
  if grep -Fqxf viewer.before viewer.after; then exit 1; fi
  cmp -s "$viewer" /opt/all/usr/bin/sousarc-logs
  mv viewer.after viewer.before
  "$xtask" verify --dest / --with-logs
  stat -c '%d:%i %n' /usr/bin/sousarc-content-server /usr/share/sousarc/info/manifest-content.json >content.before
  apply update all authority --with-logs
  stat -c '%d:%i %n' /usr/bin/sousarc-content-server /usr/share/sousarc/info/manifest-content.json >content.after
  cmp -s content.before content.after
  viewer_inodes >viewer.after
  if grep -Fqxf viewer.before viewer.after; then exit 1; fi
  cmp -s "$viewer" /opt/all/usr/bin/sousarc-logs
else
  cmp -s viewer.before viewer.after
  check_denied "$xtask" update --dest / --from /opt/all --with-logs
fi
sha256sum --check --quiet original
test -f /var/lib/sousarc/authority/images/marker
"$xtask" verify --dest /
"$xtask" check config /
"$xtask" check startup --dest /
"$xtask" check ssdf --dest /
sha256sum --check --quiet original
runuser -u sousarc-authority -- /usr/bin/sousarc-authority-server serve >auth.log 2>&1 &
a=$!
runuser -u sousarc-content -- bash -c 'umask 077; exec /usr/bin/sousarc-content-server' >content.log 2>&1 &
c=$!
trap 'kill "$a" "$c" 2>/dev/null || true; wait || true' EXIT
request() {
  printf 'GET %s HTTP/1.1\r\nHost: localhost:8443\r\nConnection: close\r\n\r\n' "$1" | timeout 4 openssl s_client -connect 127.0.0.1:8443 -servername localhost -CAfile /etc/sousarc/content/tls/public-ca.pem -verify_return_error -verify_hostname localhost -quiet >response 2>tls.log || true
  head -n1 response | grep -Eq "HTTP/1\\.[01] $2 "
}
for _ in {1..80}; do
  if request /api/v1/auth/me 401; then break; fi
  kill -0 "$a" "$c" || { echo "Server test failed" >&2; exit 1; }
  sleep 0.25
done
request /api/v1/auth/me 401 || { echo "TLS test failed" >&2; exit 1; }
request / 200
for role in authority content; do
  db=/var/lib/sousarc/$role/db
  test -n "$(find "$db" -type f -print -quit)"
  test -z "$(find "$db" -type f ! -perm 0600 -print -quit)"
  test -z "$(find "$db" -type d ! -perm 0700 -print -quit)"
done
if [[ -x $viewer ]]; then
  test "$(stat -c '%a %U:%G' "$logs/content")" = '2750 sousarc-content:sousarc-observer'
  test "$(stat -c '%a %U:%G' "$logs/authority")" = '700 sousarc-authority:sousarc-authority'
  check_denied "${observer[@]}" test -x "$logs/authority"
  check_denied "${observer[@]}" test -w "$logs/content"
  check_denied "${observer[@]}" test -x /var/lib/sousarc/content
  check_denied "${observer[@]}" test -r /etc/sousarc/content/content-server.toml
  check_denied "${observer[@]}" test -r "$key"
  for name in application db conn_authority error user_important_ops user_security_ops; do
    file="$logs/content/$name.log"
    test "$(stat -c '%a %U:%G' "$file")" = '640 sousarc-content:sousarc-observer'
    "${observer[@]}" test -r "$file"
    check_denied "${observer[@]}" test -w "$file"
    check_denied runuser -u nobody -- test -r "$file"
  done
  "$xtask" verify --dest / --with-logs
  # Open the real root with just one readable role. Capture the PTY
  # inside the disposable container and never print the log rows.
  : >screen
  close_after_paint() {
    for _ in {1..100}; do
      if grep -q 'service[.]start' screen; then printf q; return 0; fi
      sleep .05
    done
    return 1
  }
  close_after_paint | timeout 12s "${observer[@]}" env TERM=xterm-256color \
    script -qefc 'stty rows 60 cols 180; exec /usr/bin/sousarc-logs --root /' /dev/null >screen

  # Preserve already-written originals in a mixed directory across an
  # update, then check that revoking delegation restores a private tree.
  kill "$c" "$a"
  wait "$c" || true
  wait "$a" || true
  trap - EXIT
  private=$logs/content/db.log
  chmod 0600 "$private"
  chgrp sousarc-content "$private"
  check_denied "${observer[@]}" test -r "$private"
  originals() {
    stat -c '%d:%i %u:%g %a %n' "$logs"/{authority,content}{,/*.log}
    sha256sum "$logs"/{authority,content}/*.log
  }
  originals >logs.before
  apply update all --with-logs
  "$xtask" verify --dest / --with-logs
  originals >logs.after
  cmp -s logs.before logs.after
  check_denied "${observer[@]}" test -r "$private"
  "${observer[@]}" test -r "$logs/content/application.log"
  chmod 00700 "$logs/content"
  chgrp sousarc-content "$logs/content"
  chmod 0600 "$logs/content"/*.log
  chgrp sousarc-content "$logs/content"/*.log
  "$xtask" verify --dest / --with-logs
  check_denied "${observer[@]}" test -x "$logs/content"
  check_denied "${observer[@]}" test -r "$logs/content/application.log"
fi
CONTAINER
echo 'System deployment, log isolation, signed update, default / startup and mTLS verified.'
