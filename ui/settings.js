(() => {
  const tauri = window.__TAURI__;
  const invoke = tauri ? tauri.core.invoke : async () => null;
  const listen = tauri ? tauri.event.listen : async () => () => {};

  const selectModel = document.getElementById("select-model");
  const selectEffort = document.getElementById("select-effort");
  const toggleEphemeral = document.getElementById("toggle-ephemeral");
  const toggleClipboard = document.getElementById("toggle-clipboard");
  const btnThemeDark = document.getElementById("theme-dark");
  const btnThemeLight = document.getElementById("theme-light");
  const agyStatus = document.getElementById("agy-status");
  const btnAccount = document.getElementById("btn-account");
  const accountNotice = document.getElementById("account-notice");
  const updateStatus = document.getElementById("update-status");
  const btnUpdate = document.getElementById("btn-update");
  const updateNotice = document.getElementById("update-notice");
  const saveBadge = document.getElementById("save-badge");
  const btnClose = document.getElementById("btn-close");
  const btnDone = document.getElementById("btn-done");
  const btnQuit = document.getElementById("btn-quit");

  let catalogue = {};
  let currentFamily = "";
  let currentEffort = "Low";
  let currentTheme = "dark";
  let badgeTimer = null;

  function flashSaved() {
    saveBadge.classList.add("visible");
    if (badgeTimer) clearTimeout(badgeTimer);
    badgeTimer = setTimeout(() => {
      saveBadge.classList.remove("visible");
    }, 1500);
  }

  function populateEfforts(family, preferred) {
    const effortsMap = catalogue[family] || {};
    const efforts = Object.keys(effortsMap);
    if (efforts.length === 0) return;

    currentEffort = efforts.includes(preferred)
      ? preferred
      : (efforts.includes("Low") ? "Low" : (efforts.includes("Medium") ? "Medium" : efforts[0]));

    selectEffort.innerHTML = "";
    for (const eff of efforts) {
      const opt = document.createElement("option");
      opt.value = eff;
      opt.textContent = eff;
      selectEffort.appendChild(opt);
    }
    selectEffort.value = currentEffort;
  }

  function populateCatalogue(newCat, family, effort) {
    catalogue = newCat || {};
    const families = Object.keys(catalogue);
    if (families.length === 0) return;

    currentFamily = families.includes(family) ? family : families[0];
    selectModel.innerHTML = "";
    for (const fam of families) {
      const opt = document.createElement("option");
      opt.value = fam;
      opt.textContent = fam;
      selectModel.appendChild(opt);
    }
    selectModel.value = currentFamily;
    populateEfforts(currentFamily, effort);
  }

  function setThemeUI(theme) {
    currentTheme = theme === "light" ? "light" : "dark";
    btnThemeDark.classList.toggle("active", currentTheme === "dark");
    btnThemeLight.classList.toggle("active", currentTheme === "light");
  }

  async function persistAll() {
    await invoke("save_settings", {
      family: currentFamily,
      effort: currentEffort,
      clipboardWatch: toggleClipboard.checked,
      textTheme: currentTheme,
      ephemeral: toggleEphemeral.checked,
    });
    flashSaved();
  }

  selectModel.addEventListener("change", async () => {
    currentFamily = selectModel.value;
    populateEfforts(currentFamily, currentEffort);
    await persistAll();
  });

  selectEffort.addEventListener("change", async () => {
    currentEffort = selectEffort.value;
    await persistAll();
  });

  toggleEphemeral.addEventListener("change", async () => {
    await persistAll();
  });

  toggleClipboard.addEventListener("change", async () => {
    await persistAll();
  });

  btnThemeDark.addEventListener("click", async () => {
    if (currentTheme === "dark") return;
    setThemeUI("dark");
    await persistAll();
  });

  btnThemeLight.addEventListener("click", async () => {
    if (currentTheme === "light") return;
    setThemeUI("light");
    await persistAll();
  });

  btnAccount.addEventListener("click", async () => {
    const res = await invoke("open_account");
    if (res && res.message) {
      accountNotice.textContent = res.message;
      accountNotice.classList.remove("hidden");
      accountNotice.classList.toggle("error", !res.ok);
    }
  });

  btnUpdate.addEventListener("click", async () => {
    btnUpdate.disabled = true;
    btnUpdate.textContent = "Vérification…";
    updateNotice.classList.add("hidden");
    try {
      const res = await invoke("check_update");
      if (res && res.message) {
        updateNotice.textContent = res.message;
        updateNotice.classList.remove("hidden");
        updateNotice.classList.toggle("error", !res.ok);
      }
    } catch {
      updateNotice.textContent = "Erreur lors de la vérification.";
      updateNotice.classList.remove("hidden");
      updateNotice.classList.add("error");
    } finally {
      btnUpdate.disabled = false;
      btnUpdate.textContent = "Mettre à jour";
    }
  });

  btnClose.addEventListener("click", () => invoke("close_settings"));
  btnDone.addEventListener("click", () => invoke("close_settings"));
  btnQuit.addEventListener("click", () => invoke("close_app"));

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      invoke("close_settings");
    } else if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "m") {
      e.preventDefault();
      invoke("close_settings");
    }
  });

  async function init() {
    await listen("qcm:catalogue", (e) => {
      const p = e.payload;
      if (p) populateCatalogue(p.catalogue, p.family, p.effort);
    });

    await listen("qcm:settings-updated", (e) => {
      const p = e.payload;
      if (!p) return;
      if (p.family && catalogue[p.family]) {
        currentFamily = p.family;
        selectModel.value = currentFamily;
        populateEfforts(currentFamily, p.effort);
      }
      if (typeof p.clipboard_watch === "boolean") {
        toggleClipboard.checked = p.clipboard_watch;
      }
      if (typeof p.ephemeral === "boolean") {
        toggleEphemeral.checked = p.ephemeral;
      }
      if (p.text_theme) {
        setThemeUI(p.text_theme);
      }
    });

    const state = await invoke("get_initial_state");
    if (state) {
      populateCatalogue(state.catalogue, state.family, state.effort);
      toggleClipboard.checked = !!state.clipboard_watch;
      toggleEphemeral.checked = state.ephemeral !== false;
      setThemeUI(state.text_theme);
      if (state.version) {
        updateStatus.textContent = `Version actuelle : v${state.version}`;
      }
      if (state.agy_installed) {
        agyStatus.textContent = "Installé et prêt";
      } else {
        agyStatus.textContent = "Introuvable — installe agy puis connecte-toi";
        agyStatus.style.color = "var(--red)";
      }
    }
  }

  init();
})();
