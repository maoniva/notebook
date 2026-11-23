# 0011 Fetching a photo for a transcription row

Raised by the design note for Phase 4.6 (`docs/design/info-sidebar-and-viewers.md`, "The transcription row"), on
23 November 2026.

## The question

A transcription row in the info sidebar shows a small picture of the note's first page. On a device that did not
take the photo, the page photo is on the sync server until something fetches it (#188). Should the row fetch it?

## What was weighed

- **The row fetches the page photo.** Every row then shows its picture. A page photo is up to 5 MiB, and a person
  scrolling a notebook of transcribed notes on an iPhone would download one for each row they pass and keep it,
  since nothing evicts a kept photo. That is against "fetched on demand, so that an iPhone is not filled".
- **A small picture synced in each page's record**, a few kilobytes, sealed with the record. Every row shows its
  picture with no fetch. It changes the page's payload, which 4.4 has fixed, adds bytes to the records' quota for
  every page, and the device that prepares a photo would make a second, smaller one.
- **The row shows the photo only when the device holds it**, and a drawn page otherwise. No fetch, no change to a
  record. A device that never opened the viewer on a transcription shows drawn pages for it.

## What was decided for now

The third. The row follows the photos the device holds, so a transcription a person has looked at shows its
picture from then on.

## Comes up again when

The owner sees drawn pages in the iPhone's info sidebar and wants pictures there, or the page's payload is changed
for another reason and a small picture can ride with that change.
