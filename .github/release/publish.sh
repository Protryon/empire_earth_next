#!/usr/bin/env bash
# Only this step has release write access. Never run the downloaded binaries here.
set -euo pipefail

cd dist
win="EE-AOC-$LABEL-windows-x86_64.zip"
pdb="EE-AOC-$LABEL-windows-x86_64-pdb.zip"
linux="EE-AOC-$LABEL-linux-x86_64.tar.gz"
debug="EE-AOC-$LABEL-linux-x86_64-debug.tar.gz"
mac="EE-AOC-$LABEL-macos-arm64.zip"
files=("$win" "$linux" "$mac" "$pdb" "$debug")

for file in "${files[@]}"; do
  test -s "$file"
  case "$file" in
    *.zip) unzip -tq "$file" ;;
    *.tar.gz) tar -tzf "$file" >/dev/null ;;
  esac
done
build=$(unzip -p "$win" BUILD.txt)
[[ "$build" == *"@$COMMIT" ]]
[[ $(unzip -p "$mac" BUILD.txt) == "$build" ]]
[[ $(tar -xOzf "$linux" ee-aoc/BUILD.txt) == "$build" ]]
unzip -p "$win" README.txt > README.txt
sha256sum "${files[@]}" > SHA256SUMS
files+=(README.txt SHA256SUMS)

# Manual release runs use an existing version tag. Only a main push can move rolling.
tag="$LABEL"
if [[ "$LABEL" == main ]]; then
  [[ "$GITHUB_EVENT_NAME" == push && "$GITHUB_REF" == refs/heads/main ]]
  tag=rolling
else
  [[ "$tag" =~ ^v[0-9][a-zA-Z0-9.+_-]*$ ]]
  [[ $(gh api "repos/$GITHUB_REPOSITORY/commits/refs/tags/$tag" --jq .sha) == "$COMMIT" ]]
fi
repo="https://github.com/$GITHUB_REPOSITORY"
assets="$repo/releases/download/$tag"
{
  echo "[Play in your browser](https://play.eenext.workers.dev/) · [Windows x86-64]($assets/$win) · [Linux x86-64]($assets/$linux) · [macOS Apple Silicon]($assets/$mac)"
  echo
  echo "Desktop build [$build]($repo/commit/$COMMIT). Multiplayer requires matching builds, data and mods."
  echo
  cat README.txt
} > notes.md

if [[ "$tag" == rolling ]]; then
  title="Desktop builds from main"
  if gh release view rolling -R "$GITHUB_REPOSITORY" >/dev/null 2>&1; then
    # Refuse to move a rolling tag backwards on a re-run of an older commit.
    gh api --method PATCH "repos/$GITHUB_REPOSITORY/git/refs/tags/rolling" -f sha="$COMMIT" -F force=false --silent
    gh release upload rolling -R "$GITHUB_REPOSITORY" --clobber "${files[@]}"
    gh release edit rolling -R "$GITHUB_REPOSITORY" --title "$title" --notes-file notes.md
  else
    gh release create rolling -R "$GITHUB_REPOSITORY" --target "$COMMIT" --prerelease \
      --title "$title" --notes-file notes.md "${files[@]}"
  fi

  # Keep the original standalone Windows download URLs, using the very same build.
  unzip -p "$win" EE-AOC.exe > EE-AOC.exe
  unzip -p "$pdb" EE-AOC.pdb > EE-AOC.pdb
  gh api --method PATCH "repos/$GITHUB_REPOSITORY/git/refs/tags/windows-exe" -f sha="$COMMIT" -F force=false --silent
  gh release upload windows-exe -R "$GITHUB_REPOSITORY" --clobber EE-AOC.exe EE-AOC.pdb
  gh release edit windows-exe -R "$GITHUB_REPOSITORY" --notes \
    "Windows executable from [$build]($repo/commit/$COMMIT). For a new install, use the [desktop packages and setup instructions]($repo/releases/tag/rolling)."
elif gh release view "$tag" -R "$GITHUB_REPOSITORY" >/dev/null 2>&1; then
  # Preserve hand-written release notes. The setup guide is also a separate download.
  gh release upload "$tag" -R "$GITHUB_REPOSITORY" --clobber "${files[@]}"
else
  flags=(--verify-tag)
  if [[ "$tag" == *-* ]]; then flags+=(--prerelease); fi
  gh release create "$tag" -R "$GITHUB_REPOSITORY" "${flags[@]}" --title "$tag" --notes-file notes.md "${files[@]}"
fi
echo "Published [$build]($repo/releases/tag/$tag)" >> "$GITHUB_STEP_SUMMARY"
