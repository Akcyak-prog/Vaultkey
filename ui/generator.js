(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const el = (id) => document.getElementById(id);

  let currentPassword = "";
  let clipboardClearSeconds = 30;

  function applyTheme(themeId) {
    if (!themeId) return;
    document.documentElement.setAttribute("data-theme", themeId);
    localStorage.setItem("vaultkey-theme", themeId);
  }

  applyTheme(localStorage.getItem("vaultkey-theme") || "teal-dark");

  function updateStrength(label, score) {
    el("genWinStrengthLabel").textContent = label;
    const fill = el("genWinStrengthFill");
    fill.style.width = `${score}%`;
    if (score < 35) fill.style.background = "var(--danger)";
    else if (score < 60) fill.style.background = "var(--warn)";
    else fill.style.background = "var(--accent)";
  }

  async function regenerate() {
    el("genWinError").textContent = "";
    try {
      const options = {
        length: parseInt(el("genWinLength").value, 10),
        lowercase: el("genWinLower").checked,
        uppercase: el("genWinUpper").checked,
        digits: el("genWinDigits").checked,
        symbols: el("genWinSymbols").checked,
        exclude_ambiguous: el("genWinExcludeAmbiguous").checked,
      };
      const res = await invoke("generate_password", { options });
      currentPassword = res.password;
      el("genWinPassword").textContent = res.password;
      updateStrength(res.strength_label, res.strength_score);
    } catch (e) {
      el("genWinError").textContent = String(e);
    }
  }

  async function copyPassword() {
    if (!currentPassword) return;
    try {
      await invoke("copy_raw_text", {
        text: currentPassword,
        clearAfterSeconds: clipboardClearSeconds,
      });
      el("genWinStatus").textContent =
        clipboardClearSeconds > 0
          ? `Copied (clears in ${clipboardClearSeconds}s)`
          : "Password copied";
      setTimeout(() => invoke("hide_generator"), 450);
    } catch (e) {
      el("genWinError").textContent = String(e);
    }
  }

  async function syncStatus() {
    try {
      const status = await invoke("get_status");
      if (status.theme) applyTheme(status.theme);
      el("genWinHotkey").textContent = status.generator_hotkey || "Alt+G";
      clipboardClearSeconds = status.clipboard_clear_seconds ?? 30;
    } catch (_) {}
  }

  el("genWinLength").addEventListener("input", () => {
    el("genWinLengthLabel").textContent = el("genWinLength").value;
    regenerate();
  });

  ["genWinLower", "genWinUpper", "genWinDigits", "genWinSymbols", "genWinExcludeAmbiguous"].forEach((id) => {
    el(id).addEventListener("change", regenerate);
  });

  el("genWinRegenBtn").addEventListener("click", regenerate);
  el("genWinCopyBtn").addEventListener("click", copyPassword);

  window.addEventListener("keydown", async (e) => {
    if (e.key === "Escape") {
      await invoke("hide_generator");
    } else if (e.key === "Enter") {
      e.preventDefault();
      await copyPassword();
    } else if (e.key === " " && e.target === document.body) {
      e.preventDefault();
      await regenerate();
    }
  });

  listen("generator-opened", () => {
    el("genWinStatus").textContent = "Enter — copy · Space — regenerate";
    syncStatus();
    regenerate();
  });

  listen("settings-updated", (event) => {
    if (event.payload && typeof event.payload === "object") {
      if (event.payload.theme) applyTheme(String(event.payload.theme));
      if (event.payload.generator_hotkey) {
        el("genWinHotkey").textContent = String(event.payload.generator_hotkey);
      }
      if (typeof event.payload.clipboard_clear_seconds === "number") {
        clipboardClearSeconds = event.payload.clipboard_clear_seconds;
      }
    }
  });

  syncStatus();
  regenerate();
})();
