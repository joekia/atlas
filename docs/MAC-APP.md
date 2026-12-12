# The app on the Mac

The app (`app/`) can only be built and run on the Mac. The NAS type-checks it and no more. These are the steps for the Mac, kept in step with the app. Run every command in Terminal on the Mac.

The audio test tool has its own steps: `docs/MAC-TEST.md`.

## Step 1: an app that opens (Dec 11)

Get the code and run the app:

```bash
cd ~/Code/atlas_desktop_client && git pull && cd app && cargo run
```

The first time, cargo downloads and builds about 400 libraries. That takes some minutes. After that a run starts in seconds.

**What you should see:** a window titled `Atlas`, black all over, with:

- A small grey line in capitals: `// DESKTOP CLIENT · PHASE 1`.
- `ATLAS`, very large, in the tall narrow face Atlas uses for headings.
- A box drawn with a thin grey line. In it: `THE TWO HALVES`, then the sentence `The Rust side answered: Atlas 0.1.0 on macos.`, then a button `[ ASK AGAIN ]`.
- Under the box: `ASKED 1 TIME`.

Click `[ ASK AGAIN ]`. The last line should say `ASKED 2 TIMES`.

**What this shows:** Tauri builds on your Mac, the window opens, the page loads its own styles and fonts with nothing fetched from the network, and a page can call the Rust side and get an answer. Every later screen leans on that.

**Tell Claude:**

- Whether it matches. A screenshot is the quickest way.
- If the sentence is red and starts `The Rust side did not answer`, paste it.
- If the window is white or empty, say so.
- If `cargo run` stops with an error, paste its last 30 lines.

To stop the app, close its window, or press Ctrl+C in Terminal.

**Known to be placeholders:** the icon in the Dock (a plain square), and the name `Atlas` (section 11 of `docs/PROJECT.md`, question 4).
