// A new version is here (Joey, Dec 29, 2026: "a pop-up on the bottom left, similar to the release pop-up, that show's an update is
// available. Then when clicking on it, a center pop-up shows the logo, the new version, current version, and a "Update" button that
// restarts the app"). The same on the Mac.
//
// The note comes once the new version is fetched, checked and ready, so that Update works at once. It stays until it is pressed or
// sent away. Sent away it comes back only for a newer one. The bar's own words and the note of a release go before it (news.css).
"use strict";

const SHUT_UPDATE = "atlas-update-shut";
const versionWords = (one) => [one?.version, one?.number && `${updates.canary ? "Canary" : "Update"} ${one.number}`].filter(Boolean).join(" · ") || "Unknown";
const updateSentAway = () => {
  try {
    return Number(localStorage.getItem(SHUT_UPDATE)) || 0;
  } catch (unused) {
    return 0;
  }
};
const updateReady = () => updates?.ready || null;

function drawUpdateNote() {
  const ready = updateReady();
  byId("bar-update").classList.toggle("is-on", Boolean(ready) && ready.number > updateSentAway());
  // A newer one that comes while the panel is open is the one that it is about. Until it is ready there is nothing to put in.
  const open = document.querySelector(".ask-update"), goes = open?.classList.contains("is-going");
  if (open && !goes) open.querySelector("button").disabled = !ready;
  if (!ready) return;
  byId("bar-update-new").textContent = versionWords(ready);
  if (open) open.querySelector(".update-new").textContent = versionWords(ready);
}

function shutUpdateNote() {
  byId("bar-update").classList.remove("is-on");
  try {
    localStorage.setItem(SHUT_UPDATE, String(updateReady()?.number || 0));
  } catch (unused) {
    // It comes back the next time, then.
  }
}

function openUpdate() {
  const ready = updateReady();
  if (!ready || byId("ask").open) return;
  const part = el("form", "ask-part ask-update"), icon = el("img", "update-icon"), facts = el("dl", "update-facts"), keys = el("div", "line");
  icon.src = updates.canary ? "logo-canary.png" : "logo.png";
  icon.alt = "";
  for (const [label, words, name] of [["New version", versionWords(ready), "update-new"], ["This version", versionWords({ version: updates.version, number: updates.running }), "update-now"]]) {
    facts.append(el("dt", "ma-label", label), el("dd", `ma-data ${name}`, words));
  }
  const go = boxKey("Update", null, "submit");
  keys.append(go, boxKey("Later", () => answerWith(null)));
  part.append(icon, el("h2", "", updates.canary ? "ATLAS Canary" : "ATLAS"), facts, el("p", "small", "ATLAS closes and opens again. Your song waits where it was."), keys);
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
      part.classList.remove("is-going");
      [go.disabled, go.textContent] = [false, "Update"];
    }
  });
  askWith([part]);
  go.focus();
}

buttonIcon(byId("bar-update-shut"), "out", "Close");
byId("bar-update").addEventListener("click", (event) => (event.target.closest("#bar-update-shut") ? shutUpdateNote() : openUpdate()));
