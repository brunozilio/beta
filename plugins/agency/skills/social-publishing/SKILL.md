---
name: social-publishing
description: Scheduling and publishing approved content on a client's channels, through the scheduler connector or the browser tools, and the daily check of each client's queue. Use for "schedule this post", "what is approved and not scheduled?", "check the queue", "did it go out?", "reschedule", and before anything is put on a client's channel.
---

# Social publishing

Publishing is outward and hard to take back. Nothing reaches a client's channel without an approval line for that exact item and version in `agency/approvals.md`. The specialist prepares everything; the main conversation asks the person and, after the approval, the publishing step runs.

## Before scheduling

- [ ] The card is at stage 4 approved, and `agency/approvals.md` holds the line: who, when, client, item, version, file. An approval of a batch covers exactly the items listed in it.
- [ ] The file is the final full-quality file of the approved version, exactly that one, never recompressed and never an earlier version's file (a later version may carry fixes the older one lacks).
- [ ] A vertical video has its cover. The cover goes in the cover field of the video, never as a second media item (that turns the post into a two-slide carousel). Without a cover, stop and return a QUESTION.
- [ ] The caption is the approved one, with the mandatory lines; the date and time follow `brand.md`, in the client's time zone.
- [ ] Not already done: search the scheduler and the channel for the same piece. Doing it twice is a duplicate post.

## Scheduling

1. Use the scheduler connector the client's `brand.md` names (`ConnectorGet` lists what is connected). Without one, the browser tools in the person's browser, on the client's own business page.
2. Schedule with margin: a time can pass while the confirmation waits. Never schedule in the past.
3. Right after creating it, read the scheduler again: the post exists once, with the right media, cover, caption and time.
4. Write the scheduler's link to the card (`Scheduled:`) and move the card to `Scheduled`.
5. Rescheduling changes the scheduler and the card together.

## Published means a public link

"Publishing" at the scheduled time is not published. Published is the channel showing the post and a public link to it. Read it, write the link and the time to the card (`Published:`) and move it to `Published`. When the time passed and there is no public link, it is an error to report, not a success.

Comment-to-message automation is tied to the specific post: after it is published, switch it on for that post and test it with one comment. Archiving and reposting a post breaks it.

## The daily queue check

Once a day for each client (a clock watch set with `/watch`), read without changing anything:

1. The queue of the next 7 days. An empty queue in the next 48 hours is the first line, as an alert.
2. Posts marked scheduled that are already published: update the card.
3. Approved items not in the queue.
4. Items in the queue without an approval line.
5. Scheduled posts whose time passed without a public link.

Report only what needs action, each with its card and link; with nothing to report, stay silent.

## Never without the person

- Publishing, scheduling, deleting or archiving a published post, changing a profile's bio, picture or cover, and answering in the client's name all need the person's approval for that exact action, even when a similar one was approved before.
- A request sent before may have expired: check it still stands before asking again.

## Archive

After publication, the final file and the caption go to the client's archive folder (`clients/<client>/jobs/<job>/final/`, or the storage connector `brand.md` names), and the card moves to `Archived`. A file leaves the local disk only after its copy in storage is checked complete. Nothing still in progress is archived.
