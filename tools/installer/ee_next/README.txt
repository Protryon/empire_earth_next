Empire Earth Next - Rust rebuild

Prerequisites: none to install. update.bat uses Windows built-in PowerShell. It uses git if you have it installed, otherwise it downloads a portable MinGit into this folder (portable-git\) and uses that.

update.bat asks whether you also want the optional 4x textures (1.3 GB). It then:
  - fetches the newest built EE-AOC.exe from the repo's "windows-exe" release, if that is newer than the exe already here,
  - clones/updates the repository (source: Data/db, Data/ai, tools/),
  - downloads the newest open-media (and optionally open-textures-4x) release,
  - unpacks the media beside EE-AOC.exe (Data/models, textures, sounds, etc),
  - copies Data/db and Data/ai from the repo,
  - seeds Data/Random Map Scripts/AgeOfAI Options.txt only if it is missing, and preserves config.yaml and Data/ai/ageofai/settings.lua across updates.

After it finishes: run EE-AOC.exe.
