#!/bin/bash
# Builds checker.m on the Mac and runs it with the person's own switches, with every switch on and with every switch
# off, and says whether the settings and the person's dictionary are as they were. checker.sh <scratch folder>
set -u
here="$(cd "$(dirname "$0")" && pwd)"
cd "$1" || exit 1
clang -fobjc-arc -framework AppKit -framework QuartzCore "$here/checker.m" -o checker || exit 1
# One line for each setting for every app and of this program's own, its value as a digest, and the files of the
# person's dictionary by size and time: a difference shows which changed and no word of the person's.
state() {
  for domain in -g checker; do
    defaults export "$domain" - | python3 -I -c '
import hashlib, plistlib, sys
for key, value in sorted(plistlib.loads(sys.stdin.buffer.read()).items()):
    print(sys.argv[1], key, hashlib.sha256(repr(value).encode()).hexdigest()[:12])' "$domain"
  done
  ls -lR ~/Library/Spelling 2>&1
}
before="$(state)"
# macOS leaves an empty language model named by the process that asked for suggestions; each run's own is removed.
asked=()
ask() { ./checker "$@" & asked+=($!); wait $!; }
switches=(SpellingCorrection QuoteSubstitution DashSubstitution Capitalization PeriodSubstitution TextReplacement)
all() { for switch in "${switches[@]}"; do printf -- '-NSAutomatic%sEnabled %s ' "$switch" "$1"; done; }
echo "# the person's own"; ask settings answers capitals replacements times threads
echo "# all on"; ask settings answers capitals replacements typing $(all YES)
echo "# all off"; ask settings answers capitals replacements typing $(all NO)
for key in NSAllowContinuousSpellChecking CheckSpellingWhileTyping; do
  for value in YES NO; do echo "# $key $value"; ask settings "-$key" $value > one.txt; grep 'new NSTextView' one.txt; done
done
after="$(state)"
sleep 20
for process in "${asked[@]}"; do rm -rf "$HOME/Library/LanguageModeling/$(printf '%10d' "$process")-dynamic.lm"; done
[ "$before" = "$after" ] && echo "# settings and dictionary as they were" || diff <(echo "$before") <(echo "$after")
