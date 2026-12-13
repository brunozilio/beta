---
name: video-delivery
description: How a video leaves the editor: numbered versions never overwritten, the review copy and final file specs, the QA gate that must pass before anything is shown (re-transcription against the script, contact sheets, loudness and true peak, frames around every cut, the cover of each version), the APPROVAL block, adjustments by timecode and what is kept after approval. Use before sending any video version for review, when notes come back and when a version is approved.
---

# Video delivery: versions, QA and the review

Nothing is shown before it passes this gate, and nothing is called ready without the measurement that proves it. You do not hear the audio: say what you measured and ask the person to listen before approving.

## 1. Versions

- Versions are numbered `v1`, `v2`, `v3` within the same job folder. A version is never overwritten and never becomes a new job.
- Each version has `review/v<n>/<title>-v<n>.mp4` (the review copy), `work/timeline-v<n>.json`, the QA files in `review/v<n>/qa/` and, once approved, `final/<title>.mp4`.
- The file title is the same as the final file's name in the brand's pattern (language, numbering, theme).
- A version that changes only sound reuses the previous picture without re-encoding it: remix, mux, and run the same QA.

## 2. Specs

| | Review copy | Final |
|---|---|---|
| Codec | H.264, yuv420p, AAC | as `brand.md` or the destination asks; H.264 when unsure |
| Size | 1080 wide | 1080 x 1920 vertical by default, 1920 x 1080 when asked; never 4K unless asked |
| Weight | under 45 MB (re-encode around 4.5 Mbps when above) | full quality |
| Loudness | -14 LUFS integrated, true peak at most -1.5 dBTP | the same, unless `brand.md` names another target |

Measure loudness and true peak on the encoded file, since encoding raises the peak.

## 3. The QA gate

Run all of it on the file you will send, not on an intermediate. Record each result in `review/v<n>/qa/report.md`, one line each with the number, and PASS or FAIL.

1. **Words.** Re-transcribe the final audio and diff it against the approved script or the cut plan, word by word. A missing word is a cutting error until the waveform proves otherwise.
2. **Lettering.** Every caption and title matches the spoken words in order, with the brand's spelling, no lone short word, inside the safe zone, never over the mouth or face.
3. **Frames.** Contact sheets of the whole final file (one frame every 1 to 2 s) read in full, plus the frames on both sides of every cut. Look for flashes, black or frozen frames, flicker at cuts, cut heads, text off the page, a web-page look.
4. **Audio.** Integrated loudness, true peak, no clipping; music level in the first 3 to 10 seconds against the brand's last approved video; no hole in the music in the middle or at the end; picture and audio of the same duration; a clean start and end.
5. **Technical.** `ffprobe`: codec, size, fps, frame count as expected, duration.
6. **Licences.** Every music and effect clip in the timeline has its licence; the track is not in `agency/music-used.md`.
7. **Cover.** Each version has its own cover checked against this version's frames: a new version never inherits the previous cover. A vertical short goes with its cover as the cover field, never as a second media item.
8. **Taste.** Looking at the sheets: does this look made by a production house for this client, or like a template? Ugly goes back now.

Any FAIL: fix, re-render only what changed, and run the gate again. Three rounds without passing: deliver the best version saying exactly what still fails, never calling it ready.

## 4. Sending for review

The return carries:

- the absolute paths of the review copy, the final (when it exists), the timeline and the QA report;
- the title, the client, one or two lines of what it is or what changed;
- the request in the words of who asked and the direction followed;
- what was measured (loudness, peak, duration) and what you could not check (you did not listen);
- credits spent, when any;
- an APPROVAL block: "approve <title> v<n> (<path>) or send notes by timecode".

Uploading a version to a review platform the brief names is allowed before approval, as a draft; publishing, scheduling or sending to the client is not yours.

## 5. Notes come back

- Each note gets: the timecode of the version seen, the person's words, who fixes it (`video_editor`, `art_director` for the cover, the copy owner for text).
- Convert times from the version seen to the current cut; when the cut changed, build the old-to-new time table and rewrite what depended on it (lettering, effects, inserts).
- Change only what was asked and what that change broke around it; font, structure, rhythm and duration stay.
- An ambiguous note ("make it more dynamic"): return 2 or 3 numbered readings as a QUESTION.
- An attachment in a note is material the reviewer wants in the video at that point: use it, and say in the next version's notes where each one went.
- Before the next version, run `agency-retro` on the notes and say in the version's notes which learning was proposed.

## 6. After approval

- Copy the approved version to `final/` and record the approval in `log.md` (who, when, which version).
- Add the music track to `agency/music-used.md`: track, artist, source, licence, client, piece, date.
- Deliver where the brief says (the client's shared folder, the review platform), checking it was not already delivered and that the copy there is whole (same size and checksum).
- Once the delivery is confirmed, intermediates and raw copies may be cleared only when the brief says so; the finals, the timeline and the log always stay.
- A short report: what was delivered and where, what changed, what was not verified, credits spent.
