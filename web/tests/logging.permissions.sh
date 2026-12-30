#!/usr/bin/env bash
# Input for logging.permissions.ts only. Never install or run on the host.
set +x
set -Eeuo pipefail
umask 077
[[ -f /.dockerenv && -f /fixture/requests/fact && -d /srv/qa/var/log/sousarc ]] || exit 2
cd /srv/qa
req=/fixture/requests
uid=$(stat -c %u "$req")
gid=$(stat -c %g "$req")
[[ $uid -gt 0 && $uid != 28281 && $gid != 28282 ]]
service=(setpriv --reuid "$uid" --regid "$gid" --groups=28282)
viewer=(setpriv --reuid 28281 --regid 28282 --clear-groups)
server=("${service[@]}" /srv/qa/usr/bin/sousarc-authority-server --sousarc-root-dir /srv/qa)
approvals=/srv/qa/etc/sousarc/log-approvals/authority
admin=/srv/qa/var/lib/sousarc/authority/log-admin

# Administrator-controlled searchable parents. No directory listing
# rights for the server UID or the separate viewer UID.
cp -a /fixture/{usr,etc} .
cp -a /fixture/var/{cache,lib} ./var/
chown 0:0 /srv /srv/qa etc etc/sousarc
chmod 755 /srv /srv/qa etc etc/sousarc
chmod 711 var var/log
install -d -m0711 -o0 -g0 etc/sousarc/log-approvals /srv/views
install -d -m0750 -o0 -g"$gid" "$approvals"
for dir in "$admin" "$admin/used"; do
  test "$(stat -c %u:%a "$dir")" = "$uid:700"
done

# Require an actual "no matches" result, including on a grep error.
absent() {
  local rc=0
  grep -Fqf "$@" || rc=$?
  test "$rc" = 1
}
approve() {
  install -m0440 -o0 -g"$gid" "$req/$1-grant" "$approvals/grant.json"
  install -m0600 -o"$uid" -g"$gid" "$req/$1-request" "$admin/request.json"
}
reject() {
  local rc=0
  "${server[@]}" "$1" >/tmp/out 2>/tmp/err || rc=$?
  test "$rc" = 1
  test ! -s /tmp/out
  grep -q AUDIT_LOOKUP_DENIED /tmp/err
  test "$(wc -l < /tmp/err)" = 1
  absent "$req/private" /tmp/err
}
success() {
  "${server[@]}" "$1" >/tmp/out 2>/tmp/err
  test ! -s /tmp/err
  absent "$req/private" /tmp/out
}

approve lookup
chmod 0640 "$approvals/grant.json"
reject audit-lookup
test ! -e "$admin/result.json"
approve lookup
success audit-lookup
cmp -s "$admin/result.json" "$req/fact"
test "$(stat -c %u:%a "$admin/result.json")" = "$uid:600"
if "${viewer[@]}" test -r "$admin/result.json"; then exit 1; fi
rm "$admin/result.json"
reject audit-lookup
test ! -e "$admin/result.json"
approve rotate
reject audit-lookup
success audit-keys
reject audit-keys
approve second
success audit-lookup
cmp -s "$admin/result.json" "$req/fact"
test "$(grep -c '"reason":"manual"' var/log/sousarc/authority/user_security_ops.log)" = 1
absent "$req/plain" var/log/sousarc/*/*.log

wait_for_text() {
  for _ in {1..100}; do
    if grep -Eq "$1" /tmp/screen; then return 0; fi
    sleep .05
  done
  return 1
}
# Wait until a row has actually been painted, then inspect its details.
interact() {
  wait_for_text 'account[.]operation'
  printf '\r'
  wait_for_text 'account[.](create|profile)'
  printf '\033'
  sleep .15
  printf q
}
for role in authority content; do
  view=/srv/views/$role
  install -d -m0750 -o"$uid" -g28282 "$view"
  install -m0440 -o"$uid" -g28282 "$req/$role-view" "$view/grant.json"
  source_dir=/srv/qa/var/log/sousarc/$role
  tree=$view/var/log/sousarc/$role
  stage=$view/var/log/sousarc/.$role
  if "${viewer[@]}" test -r "$source_dir/application.log"; then exit 1; fi
  "${service[@]}" "/srv/qa/usr/bin/sousarc-$role-server" --sousarc-root-dir /srv/qa \
    view-logs --view-root "$view" >/tmp/out 2>/tmp/err &
  pid=$!
  for _ in {1..150}; do
    if test -f "$tree/application.log"; then break; fi
    kill -0 "$pid"
    sleep .1
  done
  test -s "$tree/application.log"
  test -s "$tree/.view.json"
  test "$(stat -c %s "$tree/.view.json")" -le 8192
  test "$(stat -c %u:%a "$stage")" = "$uid:700"
  if "${viewer[@]}" test -x "$stage"; then exit 1; fi
  for f in "$source_dir"/*.log "$tree/.view.json"; do
    dst=$tree/${f##*/}
    test "$(stat -c %u:%g:%a "$dst")" = "$uid:28282:440"
    "${viewer[@]}" test -r "$dst"
    if "${viewer[@]}" test -w "$dst"; then exit 1; fi
  done
  absent "$req/private" "$tree"/*.log "$tree/.view.json"
  grep -q 'account[.]profile' "$tree/user_important_ops.log"
  if grep -Eq '"(actor_hash|key_id)"' "$tree"/*.log; then exit 1; fi
  : > /tmp/screen
  interact | timeout 15s "${viewer[@]}" env TERM=xterm-256color script -qefc \
    "stty rows 32 cols 160; /usr/local/bin/sousarc-logs --root $view --file user_important_ops.log" \
    /dev/null >/tmp/screen 2>/tmp/uierr
  absent "$req/private" /tmp/screen /tmp/uierr
  if test "$role" = authority; then
    kill -TERM "$pid"
    wait "$pid"
    test ! -s /tmp/err
  else
    chmod 0600 "$view/grant.json"
    rc=0
    wait "$pid" || rc=$?
    test "$rc" = 1
    grep -q AUDIT_LOOKUP_DENIED /tmp/err
  fi
  test ! -s /tmp/out
  test ! -e "$tree"
  test ! -e "$stage"
done
echo 'logging permissions passed'
