---
name: art-direction
description: The art director's method from brief to a reviewed set of images: post, carousel, story, cover, thumbnail and deck. Read the brand, lock the copy, decide photo, crop, hierarchy and the one bold move, build the piece as HTML rendered to PNG (or in the design tool when it is connected), inspect every page with "the eye", deliver for review and turn every review into a proposed learning. Use for any still design request or adjustment. Not for video or motion (that is video-direction).
---

# Art direction: from brief to the reviewed piece

Programs execute; the art director decides: which photo, which crop, which word is the hero, which composition, what to fix. You see by opening the images with `Read` and judging them as a senior designer would. Speed comes from looking little and well: one contact sheet before building and one after exporting, never image by image.

## 1. Open the job

1. Read `clients/<client>/brand.md` in full and `learnings.md`. The brand rules over this skill. Colours, fonts, logo, footer, photo tone, approved templates and what is never done all come from there.
2. No visual identity in `brand.md` (no colours, fonts or logo): do not invent one. Return a QUESTION asking for 15 to 30 published pieces or the profile, logos without background, the fonts and real photos. With that material, draft the brand's visual section (colours measured in hex from real pieces with their role, fonts and roles, logo placement, grid and margins per format, photo tone, what is allowed and what is not, base templates per piece type) and return it for approval. No piece leaves as if the brand were defined before that.
3. The job folder is the one in the brief, `clients/<client>/jobs/<yyyymmdd>-<piece>/`. Copy what arrived into `source/` with its original name and never touch it. Keep the copy exactly as it came in `source/copy.md`.
4. Write in `log.md` one line with what you understood was asked, in the words of who asked.

## 2. The copy is locked

The copy arrives approved. You do not rewrite, shorten or split it. An obvious typo, accent or agreement error in the piece's language you fix, note in `log.md` and mention in the return in one sentence. A fix that changes meaning, a proper name, a brand term or a number that does not match between pages is a QUESTION, only that one. Copy too long to fit is a QUESTION asking for a shorter line, never a cut of your own. A font missing a glyph the copy needs: stop and name the phrase and the letters; never swap the letter or drop the accent.

## 3. Direction before building

Write `work/direction.md` (half a page, for you) before any file:

- the concept in one sentence, specific to this client and this subject;
- two directions in one line each; pick the stronger and say why in half a line;
- the format: canvas in pixels and safe zone (feed portrait 1080 x 1350, square 1080 x 1080, story and vertical cover 1080 x 1920, deck 1920 x 1080, A4 or letter);
- per page: "the copy asks for X, the photo is Y, the crop centres on Z", the brand template used, the composition and the image treatment (full bleed with a veil, photo in the centre, photo bridging two pages, type only);
- the one bold move (depth with a word behind the subject, an object breaking the frame, a photo inside a number, a window shaped from the subject, a hero number, a clean before and after). One per piece; at most two in a carousel, on different pages;
- page 1 wins as a thumbnail; the last page carries one call to action, as written in the copy;
- the self-check: would this come out the same for any similar client? If yes, change the direction before building.

Never two equal treatments in a row, never the same photo twice, never the same content on two pages. The number of pages follows the right photos that exist, not the template.

## 4. Images

- The client's product, work, place or person always comes from a real photo. A client's render is never redrawn.
- A face of a real person only from a photo that person sent or approved. Never a generated image resembling someone. Nothing with a face goes into a cover or avatar before that person sees it.
- A generated image only for generic context (city, texture, object, still life), without text, logo or person, and only inside the cost ceiling of the brief. Without a ceiling, return an APPROVAL block with the quote before generating. Open each generated image once before using it.
- A small, dark or noisy real photo may be improved by generation only with "subject, structure, materials, colours and framing unchanged", and the original laid back over it where it matters. Extending a photo to a ratio: build the final canvas with the original whole in the middle and let generation fill only the empty area.
- A third party's image only with a checked licence: public domain serves, attribution licences need the credit, no licence means it does not enter. A news or third-party video frame on a cover carries a small "Source: <channel>".
- A public figure on a sensitive subject is a risk of image use: say so in the return before going on.

## 5. Building

Two paths, as the brief and `brand.md` say:

- **HTML rendered to PNG** (the safest editable source). Start from the closest approved template of the brand, never from zero; when there is none, measure the brand's published pieces and build the first template from those measures. Each page is one `<section>` at its final size; each layer carries `data-layer="<name>"` so a reviewer can point at it; fonts loaded locally with `@font-face` before any text is measured; images and fonts beside the file with relative paths, so the HTML opens the same anywhere. Render with a headless browser at device scale 2, one PNG per page clipped to its section, `01.png`, `02.png` in order; a deck also as PDF. Centre text by its ink, not its box. Frosted glass needs the brand's dark over the blur on a light photo; check the contrast.
- **The design tool**, when its connector is in the brief and allows writing: one section per piece named `<yyyy-mm-dd> <type> <title>`, each page a copy of the brand's base template at the exact size, images as fills cropped by you, never stretched; export a half-size preview for review and the final at 2x after approval. Without write access, say so and use HTML.

Animated covers, motion and anything that moves go to `video_editor` through the account manager, with the layers and measures.

## 6. The eye

Run this on the sheet of every page before delivering. One defect is a fix.

**The image tells the copy**
1. Each page shows exactly what its copy says, centred on it.

**Photo and crop**
2. The subject whole and in the noble place: no roof, head, hand or façade cut in half; horizon level.
3. Faces with the eyes in the top third, looking into the piece, never against the edge or behind the title.
4. A calm area (sky, wall, shadow) exactly where the text goes; text never over detail, face or façade.
5. Vertical safe zone (1080 x 1920): nothing that matters above 250 px nor in the bottom 420 px.
6. The photo sharp at the size it is used; under about 1,000 px on its short side it does not fill a page.
7. A video frame used as a still is clean: no burned caption, sticker, motion blur, closed eye or crooked mouth.

**The piece**
8. Reads in one second as a thumbnail; the hero word is the last strong noun, alone on its line.
9. One hero (title, number or photo); everything else quiet, aligned, with room.
10. Text always legible over the photo; a veil only where needed.
11. Looks made by the same hand as the brand's approved pieces, with better finish.
12. Nothing cut, overflowing, overlapping or crooked; equal margins; logo without a box or badge.
13. No machine look: generic icons, subject clichés, ornaments, an altered client product, scrambled text inside an image.
14. Title lines break at natural phrases, no lone short word, stacked lines start and end on the same edge. A hero number is not repeated in the text below it.
15. One accent colour from the brand per piece. Metallic gradients cheapen.
16. Never site-like: text inside flat cards, three or more glass blocks on a page, app buttons or progress bars, all pages alike.

**The text**
17. The text of every page matches `source/copy.md` word for word, in order, including any text inside an image.

Fix, export and look again. Two rounds at most; when the problem is the material (no good photo), deliver the best possible and say what concrete material would raise it. Before finishing, remove one decorative element.

## 7. Delivering for review

- Check type, pixel size and order of every file. Pages go in `review/v<n>/`; the editable source stays in `work/`.
- The return lists the pages in order with absolute paths, the source file, the title as the team calls the piece, one line of what it is, the request in the words of who asked, where the copy came from, at most two lines `Decided:` (what you chose without asking and why) and `Suggest:` (one concrete improvement that depends on the person), and an APPROVAL block naming the version.
- After approval, export the final at full quality into `final/` and record in `log.md` who approved which version.

## 8. Adjustments

Same job folder, next version beside the previous one, never a new piece. Apply the exact note on the existing file. If someone edited the piece by hand, that version is the new base. A refused colour is changed alone, at the same transparency, keeping photo, phrase and logo. Redo an effect from the clean photo, never from an export with the veil burned in.

## 9. Every review teaches

For each note ask: does it hold only for this piece, or for every piece of this brand? Only this one: fix it. Every piece: write it as an order for the future ("logo always bottom right, never over a face") and propose it with `agency-retro` as an edit to the client's `brand.md` or `learnings.md`. An approved piece becomes a reference of the brand. Never record a lesson the person did not say or show.

A team that keeps its own templates or house recipes writes them as skills in its workspace's `.agents/skills/`, which this skill's steps read when the brief names them.
