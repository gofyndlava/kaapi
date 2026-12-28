#!/usr/bin/env bash
# One-time: put this folder on GitHub as gofyndlava/kaapi (main branch).
# Pushing to main starts CI and publishes the website through GitHub Pages.
set -euo pipefail
cd "$(dirname "$0")/.."
REMOTE="https://github.com/gofyndlava/kaapi.git"

if ! git config user.name >/dev/null || ! git config user.email >/dev/null; then
  echo "Set your git name and email first, for example:"
  echo "  git config --global user.name  \"Your Name\""
  echo "  git config --global user.email \"you@example.com\""
  exit 1
fi
echo "Committing as: $(git config user.name) <$(git config user.email)>"
echo "(This name and email become public on GitHub.)"

[ -d .git ] || git init -q -b main
git add -A
git status --short | head -100
git diff --cached --quiet || git commit -q -m "Kaapi: offline voice typing for Indian languages (early preview)"
git branch -M main
git remote get-url origin >/dev/null 2>&1 && git remote set-url origin "$REMOTE" || git remote add origin "$REMOTE"
git push -u origin main
echo
echo "Pushed. Website: https://gofyndlava.github.io/kaapi (live in a minute or two)"
echo "Actions:  https://github.com/gofyndlava/kaapi/actions"
