// A new version is here (Joey, Dec 29, 2026: "a pop-up on the bottom left, similar to the release pop-up, that show's an update is
// available. Then when clicking on it, a center pop-up shows the logo, the new version, current version, and a "Update" button that
// restarts the app"). The same on the Mac.
//
// The note comes once the new version is fetched, checked and ready, so that Update works at once. It stays until it is pressed or
// sent away. Sent away it comes back only for a newer one. It stands with the other notes (notices.js).
"use strict";

const SHUT_UPDATE = "atlas-update-shut";
const versionWords = (one) => [one?.version, one?.number && `${updates.canary ? "Canary" : "Update"} ${one.number}`].filter(Boolean).join(" · ") || "Unknown";
const updateSentAway = () => Number(keptChoice(SHUT_UPDATE)) || 0;
const updateReady = () => updates?.ready || null;

function drawUpdateNote() {
  const ready = updateReady();
  if (ready && ready.number > updateSentAway()) stackComes(byId("bar-update"));
  else stackGoes(byId("bar-update"));
  // A newer one that comes while the panel is open is the one that it is about. Until it is ready there is nothing to put in.
  const open = document.querySelector(".ask-update"), goes = open?.classList.contains("is-going");
  if (open && !goes) open.querySelector("button").disabled = !ready;
  if (!ready) return;
  const words = versionWords(ready);
  // The list behind the bell has it too.
  if (byId("bar-update-new").textContent !== words) noticesSoon();
  byId("bar-update-new").textContent = words;
  byId("bar-update").querySelector("img").src = atlasLogo();
  if (!open) return;
  open.querySelector(".update-new").textContent = words;
  artNumber(ready.number);
}

// Sent away or opened, it is not new in the list behind the bell any more.
const seenUpdate = () => seenNotices([`update/${updateReady()?.number}`]);

function shutUpdateNote() {
  stackGoes(byId("bar-update"));
  seenUpdate();
  keepChoice(SHUT_UPDATE, String(updateReady()?.number || 0));
}

// The moving ground of the panel (Joey, Dec 29, 2026, with a clip of flowing strokes): a grid of short strokes, each with a dot at
// its end, that turn and light up in slow waves. The same numbers as on the Mac. It ends with the panel. It begins under the art
// (release-art.js), where it would cross the bars and hide the number. The new look had it on top only, so there it is left out.
function flowUnder(canvas) {
  const GRID = 13, STEPS = 10, STILL = 6;
  const pen = canvas.getContext("2d"), wide = canvas.clientWidth, high = canvas.clientHeight, sharp = devicePixelRatio || 1;
  [canvas.width, canvas.height] = [Math.round(wide * sharp), Math.round(high * sharp)];
  pen.setTransform(sharp, 0, 0, sharp, 0, 0);
  pen.lineWidth = 0.7;
  const draw = (t) => {
    // One path for each of ten strengths of light, so that a frame is twenty strokes of the pen and not a thousand.
    const lines = Array.from({ length: STEPS }, () => new Path2D()), dots = Array.from({ length: STEPS }, () => new Path2D());
    for (let y = GRID / 2; y < high; y += GRID) {
      for (let x = GRID / 2; x < wide; x += GRID) {
        const u = x / 120, v = y / 120;
        const wave = 0.5 + 0.28 * Math.sin(1.2 * u - 0.7 * v + 0.31 * t + 0.6) + 0.22 * Math.sin(0.8 * u + 1.4 * v - 0.26 * t + 2.9);
        const part = Math.min(1, Math.max(0, (wave - 0.22) / 0.68)), light = part * part * (3 - 2 * part);
        if (light <= 0.02) continue;
        const angle = 1.5 * Math.sin(0.9 * u + 0.23 * t) + 1.3 * Math.sin(1.1 * v - 0.19 * t + 1.7) + 0.8 * Math.sin(0.7 * (u + v) + 0.15 * t + 4.1) + 0.08 * t;
        const step = Math.min(STEPS - 1, Math.floor(light * STEPS)), long = 2 + 22 * light, [toX, toY] = [x + long * Math.cos(angle), y + long * Math.sin(angle)];
        lines[step].moveTo(x, y);
        lines[step].lineTo(toX, toY);
        dots[step].moveTo(toX + 0.6, toY);
        dots[step].arc(toX, toY, 0.6, 0, 2 * Math.PI);
      }
    }
    pen.clearRect(0, 0, wide, high);
    for (let step = 0; step < STEPS; step += 1) {
      const light = (step + 0.5) / STEPS;
      pen.strokeStyle = `rgb(255 255 255 / ${0.06 + 0.5 * light})`;
      pen.stroke(lines[step]);
      pen.fillStyle = `rgb(255 255 255 / ${0.08 + 0.72 * light})`;
      pen.fill(dots[step]);
    }
  };
  draw(STILL);
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const began = performance.now();
  let drawn = began;
  const next = (now) => {
    if (!byId("ask").open || !canvas.isConnected) return;
    // Thirty a second are enough for something this slow.
    if (now - drawn >= 1000 / 30 - 2) {
      drawn = now;
      draw(STILL + (now - began) / 1000);
    }
    requestAnimationFrame(next);
  };
  requestAnimationFrame(next);
}

function openUpdate() {
  const ready = updateReady();
  if (!ready || byId("ask").open) return;
  const part = el("form", "ask-part ask-update has-release-art"), ground = el("canvas", "update-ground"), icon = el("img", "update-icon"), facts = el("dl", "update-facts"), keys = el("div", "line");
  icon.src = atlasLogo();
  icon.alt = "";
  for (const [label, words, name] of [["New version", versionWords(ready), "update-new"], ["Current version", versionWords({ version: updates.version, number: updates.running }), "update-now"]]) {
    facts.append(el("dt", "ma-label", label), el("dd", `ma-data ${name}`, words));
  }
  const go = boxKey("Update", null, "submit"), says = el("p", "small", "ATLAS closes and opens again. Your song waits where it was.");
  keys.append(go, boxKey("Later", () => answerWith(null)));
  ground.setAttribute("aria-hidden", "true");
  if (!refreshOn) part.append(ground);
  part.append(artPlace(ready.number), icon, el("h2", "", updates.canary ? "ATLAS Canary" : "ATLAS"), facts, says, keys);
  part.addEventListener("submit", async (event) => {
    event.preventDefault();
    if (part.classList.contains("is-going")) return;
    part.classList.add("is-going");
    [go.disabled, go.textContent] = [true, "One moment"];
    note(`update: ${versionWords(updateReady())} goes in now`);
    try {
      await tauri.core.invoke("update_restart");
    } catch (why) {
      note(`update: it could not be put in. ${why}`);
      Object.assign(says, { className: "small is-wrong", textContent: String(why) });
      part.classList.remove("is-going");
      [go.disabled, go.textContent] = [false, "Update"];
    }
  });
  askWith([part]);
  seenUpdate();
  if (!refreshOn) flowUnder(ground);
  go.focus();
}

buttonIcon(byId("bar-update-shut"), "out", "Close");
byId("bar-update").addEventListener("click", (event) => (event.target.closest("#bar-update-shut") ? shutUpdateNote() : openUpdate()));
