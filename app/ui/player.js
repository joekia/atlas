"use strict";

// Keep the native seek input. Only rebuild the tick marks when the duration changes.
function drawScale(length, at) {
  const ticks = byId("ticks");
  const seconds = Math.ceil(length);
  if (ticks.dataset.length !== String(seconds)) {
    ticks.dataset.length = String(seconds);
    delete ticks.dataset.elapsed;
    const unit = seconds <= 60 ? 1 : seconds <= 600 ? 5 : 15 * Math.ceil(seconds / 1800);
    const marks = document.createDocumentFragment();
    for (let time = 0; time < seconds; time += unit) {
      const mark = document.createElement("i");
      mark.dataset.at = String(time);
      mark.style.left = (100 * time / seconds) + "%";
      mark.className = time % 60 === 0 ? "minute" : time % 15 === 0 ? "quarter" : "";
      marks.append(mark);
    }
    ticks.replaceChildren(marks);
  }
  const fraction = length > 0 ? Math.max(0, Math.min(1, at / length)) : 0;
  const elapsed = Math.floor(at);
  if (ticks.dataset.elapsed !== String(elapsed)) {
    ticks.dataset.elapsed = String(elapsed);
    for (const tick of ticks.children) tick.classList.toggle("elapsed", Number(tick.dataset.at) <= elapsed);
  }
  ticks.style.setProperty("--position", (fraction * 100) + "%");
  byId("seek").setAttribute("aria-valuetext", clock(at) + " of " + clock(length));
}

function paintVolume(value) {
  const input = byId("volume");
  input.parentElement.style.setProperty("--angle", (-135 + 2.7 * value) + "deg");
  input.setAttribute("aria-valuetext", value + "%");
  // play::decibels uses cubic gain. The fallback media element is linear.
  const power = loaded ? 20 : 60;
  const level = value ? (power * Math.log10(value / 100)).toFixed(1) + " dB" : "Muted";
  byId("volume-value").textContent = level;
}

function connectPlayer() {
  const toggle = byId("toggle-queue");
  sign("toggle-queue", "queue", "Queue");
  toggle.addEventListener("click", () => {
    const root = byId("page");
    // Orbits opens full width. Keep the listening queue and other pages' preference intact.
    if (root.classList.contains("on-map")) {
      toggle.setAttribute("aria-expanded", String(root.classList.toggle("map-queue")));
      return;
    }
    const closed = root.classList.toggle("queue-closed");
    toggle.setAttribute("aria-expanded", String(!closed));
    if (!closed && matchMedia("(max-width: 900px)").matches) {
      byId("side").scrollIntoView({ block: "start" });
    }
  });
  const signal = byId("signal-path");
  document.addEventListener("pointerdown", event => {
    if (!signal.contains(event.target)) signal.open = false;
  });
  signal.addEventListener("keydown", event => {
    if (event.key === "Escape" && signal.open) {
      event.stopPropagation();
      signal.open = false;
      signal.querySelector("summary").focus();
    }
  });

  // Keep fractional steps across pointer moves. The face never follows the pointer.
  const input = byId("volume");
  const wheel = input.parentElement;
  let grip;
  paintVolume(Number(input.value));
  input.addEventListener("pointerdown", event => {
    if (event.button !== 0 || !event.isPrimary || grip) return;
    event.preventDefault();
    input.focus({ preventScroll: true });
    input.setPointerCapture(event.pointerId);
    grip = { id: event.pointerId, x: event.clientX, value: Number(input.value) };
    wheel.classList.add("held");
  });
  input.addEventListener("pointermove", event => {
    if (!grip || grip.id !== event.pointerId) return;
    const delta = (event.clientX - grip.x) * 100 / (event.shiftKey ? 1200 : 240);
    grip.x = event.clientX;
    grip.value = Math.max(0, Math.min(100, grip.value + delta));
    if (Math.round(grip.value) !== Number(input.value)) setVolume(grip.value);
  });
  function release(event) {
    if (!grip || (event.type !== "blur" && grip.id !== event.pointerId)) return;
    const { id } = grip;
    grip = null;
    wheel.classList.remove("held");
    if (input.hasPointerCapture(id)) input.releasePointerCapture(id);
  }
  for (const event of ["pointerup", "pointercancel", "lostpointercapture"]) input.addEventListener(event, release);
  window.addEventListener("blur", release);
  input.addEventListener("dblclick", () => setVolume(100));
}
