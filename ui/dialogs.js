"use strict";
(() => {
  const focusable = "button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [href], [tabindex]:not([tabindex=\"-1\"])";
  let dialogSeq = 0;

  function open({ title, message, text, initial = "", confirmLabel = "Continue", cancelLabel = "Cancel", danger = false }) {
    return new Promise((resolve) => {
      const previous = document.activeElement;
      const id = `topframe-dialog-${++dialogSeq}`;
      const overlay = document.createElement("div");
      overlay.className = "inapp-dialog-backdrop";
      const panel = document.createElement("section");
      panel.className = "inapp-dialog";
      panel.setAttribute("role", "dialog");
      panel.setAttribute("aria-modal", "true");
      panel.setAttribute("aria-labelledby", `${id}-title`);
      panel.tabIndex = -1;
      const heading = document.createElement("h2");
      heading.id = `${id}-title`;
      heading.textContent = title;
      panel.append(heading);
      if (message) {
        const copy = document.createElement("p");
        copy.textContent = message;
        copy.id = `${id}-message`;
        panel.setAttribute("aria-describedby", copy.id);
        panel.append(copy);
      }
      let input = null;
      if (text) {
        const label = document.createElement("label");
        label.className = "inapp-dialog-field";
        const caption = document.createElement("span");
        caption.textContent = text;
        input = document.createElement("input");
        input.type = "text";
        input.maxLength = 64;
        input.value = initial;
        input.setAttribute("aria-label", text);
        label.append(caption, input);
        panel.append(label);
      }
      const actions = document.createElement("div");
      actions.className = "inapp-dialog-actions";
      const cancel = document.createElement("button");
      cancel.type = "button";
      cancel.className = "btn";
      cancel.textContent = cancelLabel;
      const accept = document.createElement("button");
      accept.type = "button";
      accept.className = danger ? "btn danger" : "btn primary";
      accept.textContent = confirmLabel;
      actions.append(cancel, accept);
      panel.append(actions);
      overlay.append(panel);

      let settled = false;
      const finish = (value) => {
        if (settled) return;
        settled = true;
        document.removeEventListener("keydown", keydown, true);
        overlay.remove();
        if (previous instanceof HTMLElement && previous.isConnected) previous.focus();
        resolve(value);
      };
      const keydown = (event) => {
        if (event.isComposing) return; // Return and Escape belong to the input method
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation(); // dismiss only this dialog; the dashboard's Escape (close window) must not run
          finish(null);
          return;
        }
        if (event.key === "Enter" && input && event.target === input) {
          event.preventDefault();
          finish(input.value);
          return;
        }
        if (event.key !== "Tab") return;
        const items = [...panel.querySelectorAll(focusable)];
        if (!items.length) { event.preventDefault(); panel.focus(); return; }
        const first = items[0], last = items[items.length - 1];
        if (event.shiftKey && (document.activeElement === first || !panel.contains(document.activeElement))) {
          event.preventDefault(); last.focus();
        } else if (!event.shiftKey && (document.activeElement === last || !panel.contains(document.activeElement))) {
          event.preventDefault(); first.focus();
        }
      };
      cancel.addEventListener("click", () => finish(null));
      accept.addEventListener("click", () => finish(input ? input.value : true));
      // A click outside closes it, but not a drag that began inside (selecting the text of the field).
      let pressed = null;
      overlay.addEventListener("pointerdown", (event) => { pressed = event.target; });
      overlay.addEventListener("click", (event) => { if (event.target === overlay && pressed === overlay) finish(null); });
      document.addEventListener("keydown", keydown, true);
      document.body.append(overlay);
      // Return takes whatever has focus: a plain confirm starts on its accept button, a destructive one on Cancel.
      (input || (danger ? cancel : accept)).focus();
    });
  }

  window.TopFrameDialogs = Object.freeze({
    confirm: (message, options = {}) => open({ title: options.title || "Are you sure?", message, confirmLabel: options.confirmLabel || "Continue", danger: !!options.danger }),
    text: (title, initial = "") => open({ title, text: title, initial, confirmLabel: "Save" }),
  });
})();
