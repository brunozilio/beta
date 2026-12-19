---
name: agency-setup
description: Gets a machine and a workspace ready for the agency: diagnoses what each level needs (content, design, video) with commands that only read, proposes the installs and runs them only after the person approves, connects the services with /tools, records the licensed assets the person provides in agency/assets.md and lays out the workspace folders. Use on a new computer, when a program, model or connection is missing, or when someone says "set up the team", "what do I need to install?".
---

# Setting up the agency

Whoever asks is usually not technical. Talk plainly, do yourself everything you can, and ask the person only for what only they can do: type a system password, sign in to an account, approve a cost.

## The three levels

| Level | Unlocks | Needs | Space and time |
|---|---|---|---|
| Content | strategy, calendar, captions, scripts, SEO, research, ad copy | nothing | ready now |
| Design | pieces rendered from HTML to PNG and PDF | node 20 or later and a headless browser with its own browser build | about 1 GB, a few minutes |
| Video | editing, cutting, sound, delivery | design, plus ffmpeg with the `loudnorm`, `ass` (libass), `lut3d`, `drawtext` and `zscale` filters, ffprobe, python 3.11 or later in a virtual environment, a speech-to-text model with word timings, and enough disk | about 15 GB, 30 to 60 minutes |

Recommend the smallest level that serves what the person will do. Say the space and time of the video level before starting it.

## 1. Diagnose (read only)

Run checks that change nothing, then tell the person in two or three plain lines what works and what is missing, never the raw output.

```
uname -sm
df -h .
command -v node && node --version
command -v ffmpeg && ffmpeg -hide_banner -filters
command -v ffprobe
command -v python3 && python3 --version
command -v git
```

- In the ffmpeg filter list, look for `loudnorm`, `ass`, `lut3d`, `drawtext` and `zscale`; a build missing any is "ffmpeg without the full filters".
- For the headless browser and the speech-to-text model, check the project's own environment (its `node_modules`, its virtual environment) for the package, and that a short test runs (section 4).
- Note the operating system: give install steps for the one in front of you, and say plainly when a step is something the person must run themselves.

Report per level: `content: ready`, `design: ready | missing <items>`, `video: ready | missing <items>`.

## 2. Ask what they will use

One `AskUserQuestion`: "Text and strategy only", "Also designs", "Also videos". Then list exactly what will be installed for that level, its size and its time.

## 3. Install, only after approval

- Show the exact commands first, from the official source of each program, checked now on its own site, never from memory. Ask for approval; installing changes the machine.
- A step that asks for the system password is run by the person: give the command, say where to paste it, that the password does not show while typing, and to tell you when it finished.
- Run long installs in the background with a log and tell the person which step it is on from time to time.
- Python packages go into a virtual environment of the workspace, never the system's. Pin versions in a requirements file the workspace keeps; when a package needs an older version of another, change the file and test in a fresh environment before touching the working one.
- The same failure twice: stop and explain to the person what failed and what you need.

## 4. Check

Run the diagnosis again; "ready" is only what the checks say. For video, also a short test: generate a 2-second clip with ffmpeg, measure its loudness with `loudnorm`, and transcribe a spoken sample with word timings. Warn that the speech model downloads on first use.

## 5. Licensed assets

Music, sound effects, colour looks and paid fonts belong to the person, with their licences. They never come with the plugin and are never replaced by synthesized sound or an invented asset. Agree on a folder outside the client folders (for example `assets/music/`, `assets/sfx/`, `assets/looks/`, `assets/fonts/`) and write `agency/assets.md`:

```
| Kind | Folder | Source | Licence | Allowed uses | Notes |
|---|---|---|---|---|---|
| music | /abs/path/assets/music | <library or provider> | <licence> | client work, ads | |
```

Create `agency/music-used.md` with its header (track · artist · source · licence · client · piece · date) when it does not exist. Every skill asks when an asset is missing instead of improvising.

## 6. Connections

No connection is needed for the content level. Connect only what the person will use, one at a time, with `/tools`, checking each with a simple read (list accounts, files or projects) before the next, never a write:

| Service kind | For | Used by |
|---|---|---|
| ad account | reading and changing campaigns | `results_analyst`, `ad_operator` |
| shared drive | raw footage in, deliveries out | video, design, social media |
| design tool | building pieces in it | `art_director` (HTML replaces it) |
| approval portal or scheduler | client approval and scheduling | `social_media` |
| task tracker | the board outside the workspace | the account manager |
| music or sound library | licensed tracks and effects | `video_editor` |
| generation service | images, scenes, voice | creative, always within an approved cost |

Prefer a sign-in in the browser over an API key. A key never passes through the conversation: the person types it in the hidden field of `/tools`. Connecting an ad account does not authorise spending: every order that spends or publishes still waits for the person.

## 7. The workspace

Edits in a main git checkout are refused, so the agency's workspace should not be a git checkout. When the team wants it versioned, its repository must list the work folders as exceptions in `.agents/settings.json`, added through a pull request since that file is never edited in place:

```json
{"worktree_exceptions": ["clients/**", "agency/**", "assets/**"]}
```

Then create what is missing, never overwriting: `agency/board.md`, `agency/approvals.md`, `agency/assets.md`, `agency/music-used.md` and `clients/`. Confirm the folder is trusted when the session asks.

## 8. Close

Say what is ready, in plain words, and give two example requests for the level installed ("plan next week's posts for <client>", "make a carousel from these photos", "cut three shorts from this live"). A new client starts with `client-onboarding`.
