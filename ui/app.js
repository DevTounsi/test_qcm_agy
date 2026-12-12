(() => {
  const tauri = window.__TAURI__;
  const invoke = tauri ? tauri.core.invoke : async () => null;
  const listen = tauri ? tauri.event.listen : async () => () => {};
  const getCurrentWindow = tauri?.window?.getCurrentWindow;

  const orb = document.getElementById("orb");
  const orbLabel = document.getElementById("orb-label");
  const answerEl = document.getElementById("answer");
  const overlayEl = document.getElementById("overlay");
  const ctxMenu = document.getElementById("ctx-menu");
  const ctxSettings = document.getElementById("ctx-settings");
  const ctxClear = document.getElementById("ctx-clear");
  const ctxQuit = document.getElementById("ctx-quit");

  let isBusy = false;
  let answerText = "";
  let menuOpen = false;
  let textTheme = "dark";

  // --- Dimensionnement dynamique pour garder le reste de l'écran cliquable ---
  function syncWindowSize() {
    if (menuOpen) {
      const w = Math.max(200, Math.ceil(overlayEl.getBoundingClientRect().width) + 4);
      const h = Math.max(156, Math.ceil(overlayEl.getBoundingClientRect().height) + 4);
      invoke("set_overlay_size", { width: w, height: h });
      return;
    }

    if (!answerText) {
      invoke("set_overlay_size", { width: 36, height: 36 });
      return;
    }

    requestAnimationFrame(() => {
      const rect = overlayEl.getBoundingClientRect();
      const w = Math.max(36, Math.min(420, Math.ceil(rect.width) + 6));
      const h = Math.max(36, Math.min(260, Math.ceil(rect.height) + 4));
      invoke("set_overlay_size", { width: w, height: h });
    });
  }

  function applyTheme(theme) {
    textTheme = theme === "light" ? "light" : "dark";
    answerEl.classList.toggle("theme-light", textTheme === "light");
  }

  function setBusy(busy) {
    isBusy = !!busy;
    orb.classList.toggle("capturing", isBusy);
    orbLabel.textContent = isBusy ? "…" : "";
  }

  function setAnswer(text) {
    answerText = (text || "").trim();
    if (!answerText) {
      answerEl.textContent = "";
      answerEl.classList.add("hidden");
    } else {
      answerEl.textContent = answerText;
      answerEl.classList.remove("hidden");
    }
    syncWindowSize();
  }

  function openMenu() {
    menuOpen = true;
    ctxMenu.classList.remove("hidden");
    syncWindowSize();
  }

  function closeMenu() {
    if (!menuOpen) return;
    menuOpen = false;
    ctxMenu.classList.add("hidden");
    syncWindowSize();
  }

  // --- Clic pour capturer / Glisser pour déplacer (identique à DraggableCaptureOverlay) ---
  let pointerActive = false;
  let startX = 0;
  let startY = 0;
  let didDrag = false;

  orb.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    closeMenu();
    pointerActive = true;
    didDrag = false;
    startX = e.screenX;
    startY = e.screenY;
  });

  window.addEventListener("pointermove", (e) => {
    if (!pointerActive || didDrag) return;
    const dx = e.screenX - startX;
    const dy = e.screenY - startY;
    if (Math.hypot(dx, dy) > 4) {
      didDrag = true;
      pointerActive = false;
      orb.classList.add("dragging");
      if (getCurrentWindow) {
        getCurrentWindow()
          .startDragging()
          .catch(() => {})
          .finally(() => orb.classList.remove("dragging"));
      } else {
        orb.classList.remove("dragging");
      }
    }
  });

  window.addEventListener("pointerup", () => {
    if (!pointerActive) return;
    pointerActive = false;
    if (!didDrag && !isBusy) {
      setBusy(true);
      setAnswer("...");
      invoke("capture_screen");
    }
    didDrag = false;
  });

  // --- Menu contextuel clic droit ---
  window.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    if (menuOpen) {
      closeMenu();
    } else {
      openMenu();
    }
  });

  window.addEventListener("pointerdown", (e) => {
    if (menuOpen && !ctxMenu.contains(e.target) && e.target !== orb) {
      closeMenu();
    }
  });

  window.addEventListener("blur", () => closeMenu());

  ctxSettings.addEventListener("click", () => {
    closeMenu();
    invoke("open_settings");
  });

  ctxClear.addEventListener("click", () => {
    closeMenu();
    setAnswer("");
  });

  ctxQuit.addEventListener("click", () => {
    invoke("close_app");
  });

  // --- Raccourci local Ctrl+M (en plus du raccourci global Windows) ---
  window.addEventListener("keydown", (e) => {
    if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "m") {
      e.preventDefault();
      closeMenu();
      invoke("open_settings");
    } else if (e.key === "Escape") {
      closeMenu();
    }
  });

  // --- Événements Tauri ---
  async function init() {
    await listen("qcm:status", (e) => {
      const busy = e.payload?.busy || (e.payload?.queued || 0) > 0;
      setBusy(busy);
      if (busy && !answerText) {
        setAnswer("...");
      }
    });

    await listen("qcm:result", (e) => {
      setBusy(false);
      const ans = e.payload?.answer || "—";
      setAnswer(ans);
    });

    await listen("qcm:settings-updated", (e) => {
      if (e.payload?.text_theme) {
        applyTheme(e.payload.text_theme);
      }
    });

    const state = await invoke("get_initial_state");
    if (state) {
      applyTheme(state.text_theme);
    }
    syncWindowSize();
  }

  init();
})();
