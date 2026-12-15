#!/usr/bin/env bash
# Point git at the versioned hooks in scripts/git-hooks (run once per clone).
set -euo pipefail
cd "$(dirname "$0")/../.."
git config core.hooksPath scripts/git-hooks
chmod +x scripts/git-hooks/pre-commit
echo "git hooks: using scripts/git-hooks (pre-commit blocks credentials)"
