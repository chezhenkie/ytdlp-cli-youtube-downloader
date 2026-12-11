---
name: ytsumrizer
description: "Download the subtitles for one or more YouTube links, strip them to text, summarize each video as markdown, convert the summaries to html with the bundled converter, and clean up the downloads. Use when the user writes @ytsumrizer with one or more YouTube links."
license: MIT
---

# ytsumrizer

Turn YouTube links into text summaries the user can read. The tool does the downloading, the subtitle stripping, the html conversion and the downloads-folder cleanup. The agent reads the stripped text, writes one markdown summary per video, and makes the three tool calls in order.

## Workflow

### Prerequisite: the product

The skill carries no binary. The `ytsumrizer` product (v2.16.1 or newer; v2.16.0 was the first release with these modes but carried the converter in the Windows bundles only, so the full flow on Linux and macOS needs v2.16.1) must be installed and on PATH before step 2. Check before the interview: run `ytsumrizer --check`, take the project root from its `project root  : <root>` line, and require the platform converter file under `<root>/resources/`: `foton-md-html-converter-linux-x64` on Linux x86_64, `foton-md-html-converter-linux-arm64` on Linux arm64, and `foton-md-html-converter-macos-arm64` on macOS arm64. On Windows the bundles carried a converter since v2.16.0, the x64 build in the x64 and arm64 bundles alike (the arm64 bundle ran it under emulation); the arm64 build joined from v2.16.1. The converter file check applies there too, for `foton-md-html-converter-x64.exe` on Windows x64 and `foton-md-html-converter-arm64.exe` on Windows arm64, and the `ytsumrizer --help` text listing `--copy-to` is a secondary signal. A missing command and a failed converter check both mean the product is absent or too old (for example a v2.16.0 Linux or macOS install, whose `resources/` carries no platform converter). A failed check stops the run before the interview with the reinstall instruction below.

When it is absent or too old, offer to install it for the user: name the official latest release at https://github.com/chezhenkie/ytsumrizer/releases/latest and the bundle for the user's platform, and install it only when the user agrees, following the Install section of the repository README (the Windows setup or zip, the macOS pkg, or the Linux tar or install.sh). Never download or install a binary silently, and never from anywhere but that release page. After installing, run the same `--check` converter check again: the project root it prints must now carry the platform converter under `resources/`. Watch for an older install still winning on PATH and report that conflict instead of working around it quietly. If the user declines, or the check still fails, report that the flow cannot run without the product and stop. Do not invent the missing tool's output, and do not ask the interview questions for a run that cannot start.

### First use: defaults interview

On a fresh skill install and first use, before step 2, ask the user two things and record the answers as defaults for later runs:

- Finish action: open the result html files in tabs in the local or preferred browser, open the markdown files in the preferred markdown viewer instead, or open nothing. When a browser or viewer is chosen, record its executable path or full launch command with the choice. A display name alone does not tell a later agent where the binary is.
- Placement: let the files sit in the workspace root, or move them to a standard named folder such as `ytsummaries`. Suggest the folder name and let the user confirm or change it.

Placement holds end to end. The step 2 `--copy-to` argument is the workspace root when placement is root, and `<workspace>/<chosen folder>` when a folder is chosen. The markdown is saved in that same folder in step 4, the workspace copies are deleted from there in step 4, and the html lands beside the markdown in step 5.

After the answers, ask for permission to modify the skill with those defaults. When the user grants it, write them into `defaults.md` beside `SKILL.md` in the installed skill copy, in this shape:

```text
finish action: html-tabs
browser or viewer command: <executable path or full launch command>
placement: root
```

The finish action line holds one of `html-tabs`, `markdown-viewer` or `nothing`. The browser or viewer command line appears only when one was chosen. The placement line holds `root` or the folder name.

When the user does not grant permission, show the user the exact file and lines to write by hand, and ask the finish and placement questions again on each run until a defaults file exists. Read `defaults.md` on every later run before asking anything. Changing a default later is a normal request under the same permission rule.

### Steps 1 to 6

1. The user activates the skill with `@ytsumrizer` plus one or more YouTube links.
2. Call the tool with the summary option, the placement folder and the urls, in this form: `ytsumrizer -s --copy-to <placement folder> <urls...>`.
3. The tool downloads the subtitles to its usual downloads folder, strips them there, and copies the files it wrote into the placement folder under their existing names: the stripped alpha text and the description text file when both were produced, and the description files only when the stripper produced no text. A fresh description is not renamed or copied when its `.txt` name already exists in the downloads folder. The copies are copies, not moves, and only the files named in the copied lines landed in the placement folder. The originals stay in the downloads folder. Read the copied lines in the tool output for the exact paths and for what actually landed.
4. Read the copied text and write one summary per video as markdown in the placement folder, under the summary writing rules below. Read each summary once more against the stripped text for correctness. Save the markdown. Before deleting anything, compare the placement folder with the output folder from the `--check` output: when they are the same folder, the copied lines name the originals themselves, so delete no copied file at this step and leave them for step 6. Only then delete the copied alpha and description files the tool placed in the placement folder. Leave the downloads-folder originals untouched at this step.
5. Call the tool with the markdown paths and the conversion option, in this form: `ytsumrizer --mdconvert <markdown paths...>` (the shorthand is `-md`). The tool runs the converter bundled in the ytsumrizer install. The converter saves the html next to the markdown by default. Check that each html landed by reading the folder.
6. Call the tool a last time with the copied alpha paths the summary mode printed, or the markdown paths saved in step 4: `ytsumrizer --convertok <paths...>`. The tool deletes the files it downloaded and stripped in its downloads folder for those runs. Check the result before the finish action: every argument must print a `deleted -` line, with no `nothing to delete` and no `could not delete` line, and the downloads folder must no longer hold the run's files. Report any failure to the user. After this cleanup call, perform the recorded finish action from the defaults: open the html files in browser tabs, open the markdown files in the markdown viewer, or open nothing.

A video whose copied alpha file holds `no subtitles available` has no text. Report it to the user. Write no summary for it and convert nothing for it. Its path still goes into the step 6 call, so its downloads are cleaned like the others.

## Summary writing rules

- Write plain English for a competent colleague: short sentences, concrete verbs, real names. Cut jargon and abstract placeholders.
- Invent no facts. Every claim in a summary comes from the stripped text or the description copy.
- Put the source at the top of every summary: the title first, then the source link lines exactly as they appear in the description copy. The title is the description copy's stem. Read the links from the description copy itself.
- Name each markdown file from its alpha file stem with the `.md` extension, so `Some Video.en - alpha.txt` becomes `Some Video.en - alpha.md`. Save it in the placement folder.
- Read the finished summary once more against the stripped text before saving it. Fix or cut every claim the text does not support.
- ASCII only: straight quotes, hyphen for dash, no arrows, bullet symbols, box characters or emojis.

## Hard rules

- The step 4 deletion removes only the copies the tool placed in the placement folder. It never removes the originals in the downloads folder. When the placement folder and the output folder are the same folder, there are no separate copies, so step 4 deletes nothing.
- The downloads-folder originals are removed only by the `--convertok` call. Nothing else deletes them.
- A placeholder alpha file is reported to the user. It is never summarized.
- Check every landing by reading the folder: the copied text after step 3, the markdown after step 4, the html after step 5, and the deleted lines plus the downloads folder after step 6. A tool exit code alone proves nothing.
- A file that cannot be deleted stays where it is. Report the failure to the user and leave it alone. Forcing past permissions is not the tool's job or the agent's job.
- A recorded browser or viewer command that cannot be resolved is reported to the user. It is never guessed.
- Write `defaults.md` only after the user grants permission for it.
- Install the product only after the user agrees to the offer. The skill folder ships no binary; the only install source is the official GitHub release page.

## Files

- `SKILL.md`: this file.
- `defaults.md`: the runtime defaults file beside the installed `SKILL.md`. The first-use interview creates it in the installed copy. It does not ship in the repository skill source.

No other file ships in the skill folder in version one. The converter binary reaches the user through the ytsumrizer install, not through the skill folder.

## Limits

- The bundled converter ships per platform in `resources/` (the static linux builds also run in the musl bundles). An install whose `resources/` predates the per-platform pin reports the converter not found until the bundle is reinstalled; `--update` does not refresh `resources/`.
- `--update` and the tree updater refresh the `bin/` payloads and the cli member only. They do not refresh `resources/`, so the converter changes only when a bundle is reinstalled.
- The tool never writes the summary markdown. The agent writes it from the stripped text in step 4.
