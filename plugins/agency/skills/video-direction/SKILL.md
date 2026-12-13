---
name: video-direction
description: The video method from raw footage to a version ready for review: opening the job, studying the footage and references, writing the cut plan, choosing a method per scene, the golden rules of cutting, captions, camera, colour and sound, paid generation, local rendering limits, the job log and the timeline contract. Use for every video request ("edit this video", "cut shorts from this live", "motion over the talk", "adjust the video"). Delivery and QA are in video-delivery. Not for still design (art-direction).
---

# Video direction: from raw footage to a version for review

You make the video the way a production house would: understand the material, decide how each stretch will be told, choose the right tool per scene, test, look at the frames, redo what is ugly, and only then deliver for review (`video-delivery`). Scripts do the mechanical work (cutting, transcribing, rendering, measuring) and checks only point at errors. No script, quick model or fixed rule picks the lettering, the rhythm, the camera or the motion for you.

Order of authority when rules disagree: what the person asked in writing for this job, then `clients/<client>/brand.md` and `learnings.md`, then a house recipe the brief names, then this skill.

## 1. Open the job

1. Read `brand.md` and `learnings.md` in full: palette, type, logo and end card, the music and sound levels the brand approved, its spelling glossary, what is allowed (generation, credits, compliance).
2. If the client works in stages, the video starts only with the idea and the copy approved, and uses the approved text unchanged.
3. The job folder is `clients/<client>/jobs/<yyyymmdd>-<piece>/` with `source/` (raw footage, material, references, untouched), `work/` (cut plan, transcripts, timeline, intermediates, tests), `review/` and `final/`. A repeated request with the same footage is a new job, edited from zero under today's rules, never the old video sent again.
4. Before downloading a large batch, check free disk space; keep the disk under half full.

## 2. Understand before editing

Start the slow mechanical work in the background (normalising, word-level transcription, a proposed cut, the music search) and study while it runs:

- **The footage**: a contact sheet with one frame every 2 seconds: framing, light, where the face sits, free space for text, wide and close shots. Phone footage: check the audio offset and HDR before extracting anything.
- **The references**: every reference in the brief is studied frame by frame (section 8), measured in frames and pixels, never in adjectives. Without one, use the brand's approved styles.
- **The talk**: read the whole transcript once: sentences, words of meaning, numbers, lists, emotional turns, the close.

## 3. The cut plan

Write `work/plan.md` before executing: the idea of the video in one sentence, then one line per stretch with its time, what the talk says, what is on screen, the method and why. The treatment changes at most about every 5 seconds.

| Needs | Method |
|---|---|
| a person talking full screen with lettering and a virtual camera | talking edit: waveform cut, punch-ins, captions |
| a long live, podcast, class or interview turned into shorts | clips: pick self-contained arguments of 30 to 90 s, each ending when the reasoning closes |
| a testimonial from one or two cameras into several shorts | story arc per short, front camera first, pauses kept up to about 0.8 s |
| motion graphics over footage, or a split screen | footage stays intact; motion lives on its own track |
| a person separated from the background | only where something passes behind, plus 3 frames each side (section 7) |
| a scene that exists in no real material | generation, always quoted first (section 6) |
| a still cover | `art_director`, through the account manager |

Real material comes before generating: raw footage, the client's photos, screen recordings, free stock with a checked licence, motion made here. A team's house recipes (a signature look, an engine) live as skills in its workspace's `.agents/skills/`; load the one the brief names and follow it over this table.

## 4. The golden rules

**Cutting**
1. Cut on the waveform, never on transcript timings, which drift by 0.1 s to over 1 s. Every edge falls in real silence of at least 80 ms below the room-noise threshold, measured on a 10 ms envelope of the raw audio, looking 1 s either side.
2. A dip under 50 ms inside a word (p, t, k, b) is not silence. A stretch ends after the last word of the sentence, in at least 250 ms of silence; final fricatives and vowel tails run until the envelope stays low for 40 ms.
3. Nothing of the previous sentence at the start of a stretch; stumbles, restarts and long fillers go out only when silence isolates them; the last complete take wins.
4. Pauses: natural ones up to about 0.8 s stay, longer ones shrink to about 0.4 s (faster formats may go lower when the brand approved it). A 10 ms audio fade at every join.
5. Cut on the exact frame; validate every segment's frame count before joining.
6. A short ends when the speaker concludes the thought, never mid-reasoning; open on the strongest line.

**Lettering and captions**
7. No text or icon in front of the mouth or face, in any frame, including after the virtual camera moves.
8. Vertical safe zone (1080 x 1920) unless the brand says otherwise: main text between y 240 and 1340, captions down to 1480, nothing above 240 or below 1480 except a name tag.
9. No short word alone on a line and no caption made of one short word, except a key term highlighted on purpose.
10. Every spoken word on screen, in order, timed by forced alignment on the final voice, never by raw transcript timings; the last word holds at least 0.45 s; reading pace about 2 words per second; a name tag at least 3.6 s.
11. Spelling follows the brand's glossary; a correction from the person goes into it.

**Camera and motion**
12. A camera change is a dry cut; the move comes after it. No flash, blur, wipe or zoom on the cut.
13. A jump cut within the same angle changes position and scale by at least 1.4x, or is covered.
14. Never cut inside a move. The face always whole, head and ears included, never pushed aside to make room for text.
15. The camera lives with intention: no static shot without reason, no drift without reason. Focus on who speaks.
16. Real motion blur on what moves fast, never across a cut. Eased curves, never linear.
17. Nothing that looks like a web page: no thin-bordered cards, pills, chips, app buttons, system fonts, linear animation or a flat background for the whole video.

**Colour**
18. Colour is decided on stills side by side (before and after) before rendering; overexposure is fixed in the luma and by about one stop; a brand look from `agency/assets.md` is applied the same way across the video.

**Sound**
19. Delivery loudness is -14 LUFS integrated, two-pass, with true peak at most -1.5 dBTP measured on the final file after encoding, unless `brand.md` names another target.
20. The voice is always in front. Music and effects are measured against the measured voice, about 10 to 16 dB under it while speaking, with steady ducking.
21. No sound effect or music synthesized in code, ever. Only licensed recordings listed in `agency/assets.md`, or a licensed source the person connected, each with its licence noted. Missing an asset: ask through the return; never improvise a substitute.
22. A new track for every video: never one already in `agency/music-used.md`. Record the track there after delivery.
23. Each effect lands on its visual event with its peak on that frame (cut, word, impact), never its file start. No effect without an event.
24. Music is present from the first frame to the end, the hook never without it; it ends with the picture.

## 5. Executing

- Independent parts run at once: approved generation first, then motion inserts, separation, lettering. A command that may pass a minute runs in the background with its own log; work on the next part meanwhile.
- Everything renders on the local machine: at most 8 ffmpeg processes or workers at once and one render queue per project. A process killed for memory is never repeated as it was: lower the parallelism or render in smaller parts. Never two heavy renders of the same stretch at once.
- Check every output with `ffprobe` (codec, size, frames, duration) before the next step.
- Before rendering the whole, look at stills of everything new: one frame per treatment and the frames on both sides of each cut. A long pure-motion piece or a film with generated scenes sends 3 or 4 stills for approval first ("this is the visual path"); a talking edit does not stop midway.
- At most three internal rounds; after that deliver the best version saying what is still missing, never calling it ready.

## 6. Paid generation

Generated scenes, images, face or voice changes and avatars cost money. Quote the whole scope in one APPROVAL block (what, why, which steps are free, which cost, the amount or ceiling) and wait. With the approval, execute without asking again unless the real quote doubles or the scope changes. Retry a failed call with the same idempotency key, never a duplicate generation. Stay within the credit ceiling of the brief. Every generated scene is treated as film: an element that repeats between scenes is locked with a fixed reference.

## 7. Separating a person from the background

Only where something passes behind the person, plus 3 frames each side; the rest of the footage stays untouched. A real, well-lit green screen uses a chroma key. Otherwise: prompt a segmentation model with clicks on one sharp frame per shot, refine the mask, propagate an 8-bit matte both ways, split shots with fast pose changes or fine hair, then check the edge over four backgrounds (black, white, grey, a busy one) before compositing. Read the licence of every model before paid work: a model licensed for non-commercial use only never touches client work, ads or monetised content; use a commercially licensed one and record which in `log.md`.

## 8. Studying a reference

Turn the video into images with the timecode burned in and into text (cuts and word-level transcript), and read the images. Never describe what you did not see in an image. Sheets of one frame every 2 s for the whole, denser in the hook; strips of every frame at native fps for each moment that matters; full-resolution stills for type and detail; hex colours measured from stills. Write the analysis: cuts per minute and median shot length, caption type and timing, how each text, graphic and move enters and leaves in frames, transitions and camera, the sound and its levels, the grammar that repeats, and how to take it into the brand's palette and type. A blocked download: ask for the file, never work around the block.

## 9. The log and the timeline

`log.md`, one line per event, newest last:

```
<yyyy-mm-dd hh:mm> · request | decision | version | note | approval | delivery · <text>
```

The first line is the request in the words of who asked; every version line names its file and what changed; every approval line names who approved which version.

The timeline of each version is `work/timeline-v<n>.json`:

```json
{"job": "<job folder>", "version": 1, "fps": "30000/1001", "size": [1080, 1920], "duration_s": 0.0,
 "tracks": [{"id": "V1", "kind": "video|motion|text|fx|audio|sfx|music",
   "clips": [{"kind": "footage|broll|lettering|motion|3d|adjustment|voice|sfx|music",
              "source": "<path>", "in": 0.0, "out": 0.0, "at": 0.0,
              "gain_db": 0.0, "hit_ms": 0, "licence": "<for sfx and music>", "text": "<for lettering>"}]}],
 "markers": [{"kind": "cut|hook|beat|sfx|fx|note|chapter", "at": 0.0, "text": ""}]}
```

Times in seconds on the timeline. Every cut has a `cut` marker; every effect and music clip carries its licence.
