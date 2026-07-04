#!/usr/bin/env bash
#
# release.sh — build, tag, and publish a GitHub release for EchoTalk.
#
#   bash packaging/release.sh              # version derived from echotalk/__init__.py
#   bash packaging/release.sh v0.2.0       # explicit version
#   RELEASE_SKIP_BUILD=1 bash packaging/release.sh v0.2.0   # upload prebuilt dist/ assets
#
# Publishes ONLY the current platform's artifact (PyInstaller can't cross-compile).
# For a multi-platform release, run this on each OS — the second run uploads to the
# existing release. Or use the GitHub Actions workflow (see packaging/README.md).
#
set -euo pipefail

ROOT="$( cd "$( dirname "${BASH_SOURCE[0]}" )/.." && pwd )"   # echo-talk/
cd "$ROOT"

say() { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
err() { printf '\033[1;31mError:\033[0m %s\n' "$*" >&2; }

# ---- version ---------------------------------------------------------------
VERSION="${1:-}"
if [ -z "$VERSION" ]; then
  VERSION="$(python3 -c 'import re;print("v"+re.search(r"__version__\s*=\s*\"([^\"]+)\"",open("echotalk/__init__.py").read()).group(1))')" \
    || { err "could not read __version__ from echotalk/__init__.py"; exit 1; }
fi
case "$VERSION" in v*) ;; *) VERSION="v$VERSION";; esac
say "Releasing EchoTalk $VERSION"

# ---- prerequisites (guide setup if missing) --------------------------------
fail=0
if ! command -v gh >/dev/null 2>&1; then
  err "'gh' CLI is not installed."
  echo "    macOS:   brew install gh && gh auth login"
  echo "    linux:   https://cli.github.com/  then:  gh auth login"
  fail=1
elif ! gh auth status >/dev/null 2>&1; then
  err "gh is not authenticated. Run:  gh auth login"
  fail=1
fi
if ! git rev-parse --verify HEAD >/dev/null 2>&1; then
  err "not inside a git repository."; fail=1
fi
REMOTE="$(git remote get-url origin 2>/dev/null || true)"
if [ -z "$REMOTE" ]; then
  err "no 'origin' remote configured. Create a GitHub repo for this project:"
  echo "    gh repo create <you>/echotalk --public --source=. --remote=origin --push"
  echo "  or, for an existing empty GitHub repo:"
  echo "    git remote add origin git@github.com:<you>/echotalk.git && git push -u origin HEAD"
  fail=1
fi
[ "$fail" = 0 ] || { echo; err "fix the above, then re-run."; exit 1; }

# ---- clean tree ------------------------------------------------------------
if [ -n "$(git status --porcelain)" ]; then
  err "working tree has uncommitted changes. Commit or stash first:"
  git status --short >&2
  exit 1
fi

# ---- build -----------------------------------------------------------------
if [ "${RELEASE_SKIP_BUILD:-0}" = "1" ]; then
  say "RELEASE_SKIP_BUILD=1 — skipping build, using existing dist/"
else
  say "Building artifacts for the current platform"
  bash packaging/build.sh
fi

shopt -s nullglob
assets=(dist/echotalk-linux-*.tar.gz dist/EchoTalk-*.app.tar.gz)
shopt -u nullglob
[ "${#assets[@]}" -gt 0 ] || { err "no artifacts in dist/ — nothing to release."; exit 1; }
say "Assets: ${assets[*]}"

# ---- tag + push ------------------------------------------------------------
if git rev-parse -q --verify "refs/tags/$VERSION" >/dev/null; then
  say "Tag $VERSION already exists locally"
else
  say "Creating tag $VERSION"
  git tag -a "$VERSION" -m "EchoTalk $VERSION"
fi
say "Pushing tag $VERSION to origin"
git push origin "$VERSION"

# ---- release ---------------------------------------------------------------
NOTES_FILE="$ROOT/packaging/release-notes.md"
notes_args=(--generate-notes)
[ -f "$NOTES_FILE" ] && notes_args=(--notes-file "$NOTES_FILE")

if gh release view "$VERSION" >/dev/null 2>&1; then
  say "Release $VERSION already exists — uploading assets"
  gh release upload "$VERSION" "${assets[@]}" --clobber
else
  say "Creating GitHub release $VERSION"
  gh release create "$VERSION" "${assets[@]}" --title "EchoTalk $VERSION" "${notes_args[@]}"
fi

# ---- done ------------------------------------------------------------------
REPO="$(gh repo view --json nameWithOwner -q .nameWithOwner)"
echo
say "Published $VERSION to $REPO"
echo "Users install with:"
echo "  curl -fsSL https://github.com/$REPO/raw/HEAD/packaging/install.sh | ECHOTALK_REPO=$REPO bash"
echo
echo "Tip: to hardcode the repo so users don't pass ECHOTALK_REPO, edit REPO at the top of"
echo "     packaging/install.sh, commit, and push."
