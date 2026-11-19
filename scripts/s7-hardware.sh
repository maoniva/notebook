#!/bin/bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
bash "$here/run-scenario.sh" s7-hardware \
  select:1012 "hw:Hello there" sleep:0.5 shot:typed dump:typed \
  chord:left chord:left chord:left sleep:0.5 dump:left \
  chord:shift+left chord:shift+left sleep:0.5 shot:shift-left dump:shift-left \
  chord:right sleep:0.3 chord:alt+left sleep:0.5 dump:word-left \
  chord:alt+right sleep:0.5 dump:word-right \
  chord:cmd+right sleep:0.5 dump:line-end \
  chord:cmd+left sleep:0.5 dump:line-start \
  chord:down sleep:0.5 dump:down chord:up sleep:0.5 dump:up \
  chord:shift+down sleep:0.5 shot:shift-down dump:shift-down \
  chord:right select:1023 chord:backspace chord:backspace sleep:0.5 dump:backspace \
  chord:return sleep:0.5 dump:return \
  chord:cmd+z sleep:0.8 dump:cmd-undo chord:shift+cmd+z sleep:0.8 dump:cmd-redo \
  chord:alt+backspace sleep:0.5 dump:word-delete
