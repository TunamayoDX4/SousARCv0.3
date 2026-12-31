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
[[ $uid -gt 0 && $uid != 28281 && $gid != 28281 && $gid != 28282 ]]
service=(setpriv --reuid "$uid" --regid "$gid" --clear-groups)
nonmember=(setpriv --reuid 28281 --regid 28281 --clear-groups)
viewer=(setpriv --reuid 28281 --regid 28281 --groups=28282)
server=("${service[@]}" /srv/qa/usr/bin/sousarc-authority-server --sousarc-root-dir /srv/qa)
approvals=/srv/qa/etc/sousarc/log-approvals/authority
admin=/srv/qa/var/lib/sousarc/authority/log-admin
logs=/srv/qa/var/log/sousarc

# Only the stopped harness's fresh logs are mounted read-write.
cp -a /fixture/{usr,etc} .
cp -a /fixture/var/{cache,lib} ./var/
chown 0:0 /srv /srv/qa etc etc/sousarc var var/log
chmod 755 etc etc/sousarc
chmod 711 /srv /srv/qa var var/log "$logs"
install -d -m0711 -o0 -g0 etc/sousarc/log-approvals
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
denied() {
  local rc=0
  "$@" || rc=$?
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
denied "${viewer[@]}" test -r "$admin/result.json"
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

for dir in /srv /srv/qa /srv/qa/var /srv/qa/var/log "$logs"; do
  "${viewer[@]}" test -x "$dir"
  denied "${viewer[@]}" test -r "$dir"
  denied "${viewer[@]}" test -w "$dir"
done
check_private() {
  local data dir path
  for data in /srv/qa/var/lib/sousarc/{authority,content}; do
    for dir in "$data/db" "$data/log-state" "$data/connect-keys/private"; do
      test -d "$dir"
      denied "${viewer[@]}" test -r "$dir"
      denied "${viewer[@]}" test -w "$dir"
      denied "${viewer[@]}" test -x "$dir"
    done
  done
  for path in "$admin" "$admin/result.json" "$approvals/grant.json" \
    var/lib/sousarc/authority/log-keys/actor-* etc/sousarc/{authority,content}/tls/*.key; do
    test -e "$path"
    denied "${viewer[@]}" test -r "$path"
    denied "${viewer[@]}" test -w "$path"
  done
}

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
terminal() {
  local options=$1
  shift
  timeout 15s "$@" env TERM=xterm-256color script -qefc \
    "stty rows 32 cols 160; exec /usr/local/bin/sousarc-logs --root /srv/qa --no-color $options" \
    /dev/null >/tmp/screen 2>/tmp/uierr
}
check_screen() {
  test ! -s /tmp/uierr
  absent "$req/private" /tmp/screen /tmp/uierr
  denied grep -Eq 'actor_hash|key_id' /tmp/screen
}
reject_view() {
  denied terminal "$@" </dev/null
  check_screen
  test "$(wc -l < /tmp/screen)" = 1
  grep -Eq '閲覧|許可|権限|拒否' /tmp/screen
}
show_view() {
  : > /tmp/screen
  interact | terminal "$1" "${viewer[@]}"
  check_screen
  grep -q "$role" /tmp/screen
}

# No service or viewer remains running during a permission change.
sha256sum "$logs"/*/*.log >/tmp/originals
for role in authority content; do
  other=content
  if [[ $role = content ]]; then other=authority; fi
  dir=$logs/$role
  file=$dir/user_important_ops.log
  options="--role $role --file user_important_ops.log"
  test "$(stat -c %u:%a "$dir")" = "$uid:700"
  original_gid=$(stat -c %g "$dir")
  for f in "$dir"/*.log; do
    test "$(stat -c %u:%g:%a:%h "$f")" = "$uid:$original_gid:600:1"
  done
  denied "${viewer[@]}" test -r "$file"
  reject_view "$options" "${viewer[@]}"

  chgrp 28282 "$dir" "$dir"/*.log
  chmod 2750 "$dir"
  chmod 0640 "$dir"/*.log
  test "$(stat -c %u:%g:%a "$dir")" = "$uid:28282:2750"
  "${viewer[@]}" test -r "$dir"
  "${viewer[@]}" test -x "$dir"
  denied "${viewer[@]}" test -w "$dir"
  denied "${viewer[@]}" touch "$dir/write-test" 2>/dev/null
  check_private
  for f in "$dir"/*.log; do
    test "$(stat -c %u:%g:%a:%h "$f")" = "$uid:28282:640:1"
    "${viewer[@]}" cat "$f" >/dev/null
    denied "${viewer[@]}" test -w "$f"
    denied "${nonmember[@]}" test -r "$f"
  done
  denied "${viewer[@]}" bash -c "true >> \"\$1\"" _ "$file" 2>/dev/null
  denied "${viewer[@]}" test -x "$logs/$other"
  denied "${viewer[@]}" test -r "$logs/$other/user_important_ops.log"
  reject_view "--role $other --file user_important_ops.log" "${viewer[@]}"
  reject_view "$options" "${nonmember[@]}"
  "${viewer[@]}" grep -q 'account[.]profile' "$file"
  if [[ $role = authority ]]; then
    "${viewer[@]}" grep -q '"actor_hash":"[0-9a-f]\{64\}"' "$file"
    "${viewer[@]}" grep -q '"key_id":"[0-9a-f]\{16\}"' "$file"
  fi
  show_view "$options"
  show_view "--file user_important_ops.log"

  # These modes and the wrong GID still permit an ordinary read.
  # Five octal digits explicitly clear a directory's setgid bit.
  chmod 00750 "$dir"
  "${viewer[@]}" test -r "$file"
  reject_view "$options" "${viewer[@]}"
  chmod 2750 "$dir"
  chmod 0644 "$file"
  "${viewer[@]}" test -r "$file"
  reject_view "$options" "${viewer[@]}"
  chmod 0640 "$file"
  chgrp 28281 "$file"
  "${viewer[@]}" test -r "$file"
  reject_view "$options" "${viewer[@]}"
  chgrp 28282 "$file"

  chmod 0600 "$dir"/*.log
  chmod 00700 "$dir"
  chgrp "$original_gid" "$dir" "$dir"/*.log
  denied "${viewer[@]}" test -r "$file"
  reject_view "$options" "${viewer[@]}"
  test "$(stat -c %u:%g:%a "$dir")" = "$uid:$original_gid:700"
  for f in "$dir"/*.log; do
    test "$(stat -c %u:%g:%a:%h "$f")" = "$uid:$original_gid:600:1"
  done
done
sha256sum --check --quiet /tmp/originals
echo 'logging permissions passed'
