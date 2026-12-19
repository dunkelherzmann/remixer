#!/bin/sh
# Sends a commit from this checkout to a worker machine's herbs-remixer clone over the local network, as REF there,
# through Master Control (mc-exec). Nothing goes through GitHub: the project is local until a release (since
# 2026-12-14). Taken from Herb's Download Manager.
#
#   scripts/send-commit.sh MACHINE SHA REF
#
# Makes the clone (~/Projects/herbs-remixer) when it's missing, asks it which commits it holds, bundles SHA without
# those the Mac has too (git bundle; the whole history for a new clone), copies the bundle there (mc-exec --put) and
# fetches it into REF. A clone that already holds SHA only gets REF set. Exits 0 once REF names SHA there; otherwise
# prints why and exits 1. scripts/check.sh sends the commit under test as refs/checks/run/<commit>-<pid>.
# On the machine named windows mc-exec runs cmd, which has no `test` and leaves `~` as is (a run there once made the
# clone in a folder named ~ under Master Control's work folder): the commands use %USERPROFILE% and cmd's own syntax.
set -u
[ $# = 3 ] || { echo "usage: scripts/send-commit.sh MACHINE SHA REF" >&2; exit 2; }
machine=$1 ref=$3
root="$(cd "$(dirname "$0")/.." && pwd)"
sha="$(git -C "$root" rev-parse --verify -q "$2^{commit}")" || { echo "send-commit: no commit $2 here" >&2; exit 1; }
name="hrx-send-$(printf '%.12s' "$sha")-$$.bundle"
case "$machine" in
windows)
    dir='%USERPROFILE%\Projects\herbs-remixer' repo="\"$dir\"" there="\"%USERPROFILE%\\$name\"" drop="del /q"
    init="(if not exist \"$dir\\.git\" git init -q -b main $repo)" ;;
*)
    repo='~/Projects/herbs-remixer' there="~/$name" drop="rm -f"
    init="(test -e $repo/.git || git init -q -b main $repo)" ;;
esac
tips="$(mc-exec "$machine" "$init && git -C $repo for-each-ref \"--format=%(objectname)\" refs/heads refs/remotes refs/checks")" \
    || { echo "send-commit: can't read the clone's commits on $machine" >&2; exit 1; }
# The bundle leaves out what the clone holds and the Mac knows; with none in common it carries the whole history.
basis="$(printf '%s\n' "$tips" | tr -d '\r' | grep -E '^[0-9a-f]{40}$' \
    | git -C "$root" cat-file --batch-check='%(objectname) %(objecttype)' | awk '$2 == "commit" { print "^" $1 }')"
tmp="refs/checks/send/$(printf '%.12s' "$sha")-$$"
local_file="${TMPDIR:-/tmp}/$name"
trap 'git -C "$root" update-ref -d "$tmp" 2>/dev/null; rm -f "$local_file"' EXIT
trap 'exit 1' TERM INT HUP  # a stop still runs the EXIT trap's cleanup
git -C "$root" update-ref "$tmp" "$sha" || exit 1
if made="$(printf '%s\n%s\n' "$tmp" "$basis" | git -C "$root" bundle create -q "$local_file" --stdin 2>&1)"; then
    mc-exec "$machine" --put "$local_file" "~/$name" >/dev/null || {
        mc-exec "$machine" "$drop $there" >/dev/null 2>&1  # a copy cut short
        echo "send-commit: can't copy the bundle to $machine" >&2; exit 1; }
    mc-exec "$machine" "git -C $repo fetch -q $there +$tmp:$ref"; got=$?
    mc-exec "$machine" "$drop $there" >/dev/null 2>&1
    [ $got = 0 ] || { echo "send-commit: $machine couldn't fetch the bundle into $ref" >&2; exit 1; }
else
    # An empty bundle: the clone holds the commit already.
    case "$made" in *"empty bundle"*) ;; *) printf '%s\n' "$made" >&2; echo "send-commit: no bundle of $sha" >&2; exit 1 ;; esac
    mc-exec "$machine" "git -C $repo update-ref $ref $sha" || { echo "send-commit: can't set $ref on $machine" >&2; exit 1; }
fi
