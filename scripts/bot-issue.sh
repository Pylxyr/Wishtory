#!/usr/bin/env bash
# The issues the workflows open for themselves, found so that nobody else's can stand in for one: written by
# the Actions bot, with exactly this title. Anyone can open an issue with such a title or quote a hidden line
# of ours, and the search box matches parts of titles. Needs the GitHub CLI with GH_TOKEN and GITHUB_REPOSITORY.
#
#   bot-issue.sh number <title>             the open one's number, or nothing
#   bot-issue.sh closed-bodies <title>      the descriptions of the closed ones
#   bot-issue.sh report <title> <body.md>   update the open one, or open one
#   bot-issue.sh resolve <title> <comment>  close the open one, if there is one
set -euo pipefail
# Without this a failed lookup inside $(...) goes unnoticed: a second issue would be opened, or nothing done.
shopt -s inherit_errexit

# query <open|closed> <jq expression over each match>
query() {
  TITLE="$title" gh api --paginate \
    "repos/${GITHUB_REPOSITORY:?}/issues?state=$1&creator=github-actions%5Bbot%5D&per_page=100" \
    --jq ".[] | select(.pull_request == null and .user.login == \"github-actions[bot]\" and .title == env.TITLE) | $2"
}

command="${1:?usage: bot-issue.sh number|closed-bodies|report|resolve <title> [body file or comment]}"
title="${2:?the title is missing}"
# Read in full before cutting to one line: cutting a running command short makes it fail.
number() {
  local found
  found="$(query open .number)"
  found="${found%%$'\n'*}"
  if [ -n "$found" ] && ! [[ "$found" =~ ^[0-9]+$ ]]; then
    echo "The issue lookup did not answer with a number: $found" >&2
    return 1
  fi
  printf '%s' "$found"
}
case "$command" in
  number) number ;;
  closed-bodies) query closed .body ;;
  report)
    issue="$(number)"
    if [ -n "$issue" ]; then
      gh issue edit "$issue" --body-file "${3:?}"
    else
      gh issue create --title "$title" --body-file "${3:?}"
    fi
    ;;
  resolve)
    issue="$(number)"
    if [ -n "$issue" ]; then gh issue close "$issue" --comment "${3:?}"; fi
    ;;
  *)
    echo "Unknown command: $command" >&2
    exit 2
    ;;
esac
