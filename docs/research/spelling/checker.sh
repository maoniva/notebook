#!/bin/bash
# Builds checker.m on the Mac and runs it with the person's own switches, with every switch on and with every switch
# off, and says whether the settings and the person's dictionary are as they were. checker.sh <scratch folder>
set -u
here="$(cd "$(dirname "$0")" && pwd)"
cd "$1" || exit 1
clang -fobjc-arc -framework AppKit -framework QuartzCore "$here/checker.m" -o checker || exit 1
# The names and sizes of what changed are shown, and no word of the person's.
state() { defaults read -g; ls -lR ~/Library/Spelling 2>&1; }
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
