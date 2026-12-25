(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const state = {
    exists: false,
    unlocked: false,
    activeTag: "",
    favoritesOnly: false,
    allTags: [],
    autoLockMinutes: 25,
    clipboardClearSeconds: 30,
    hotkey: "Alt+A",
    generatorHotkey: "Alt+G",
    autostartEnabled: false,
    startMinimized: false,
    auditStaleDays: 180,
    theme: localStorage.getItem("vaultkey-theme") || "teal-dark",
    savedThemeBeforeSettings: "teal-dark",
    recordedHotkey: "Alt+A",
    recordedGenHotkey: "Alt+G",
    recordingTarget: null, // "popup" | "generator" | null
    settingsSnapshot: null,
    vaultPath: "",
    isMobile: false,
  };

  const THEMES = [
    { id: "teal-dark", label: "Emerald", color: "#2dd4bf" },
    { id: "ocean-dark", label: "Ocean", color: "#38bdf8" },
    { id: "violet-dark", label: "Amethyst", color: "#a78bfa" },
    { id: "amber-dark", label: "Amber", color: "#f59e0b" },
    { id: "mono-dark", label: "Graphite", color: "#e4e4e7" },
    { id: "light", label: "Light", color: "#0d9488" },
  ];

  const el = (id) => document.getElementById(id);

  const AVATAR_COLORS = [
    "#0f766e", "#1d4ed8", "#6d28d9", "#b45309", "#be123c", "#0369a1", "#15803d", "#4338ca",
  ];

  function createEntryAvatar(title) {
    const clean = (title || "?").trim();
    const initial = clean ? clean[0].toUpperCase() : "?";
    let hash = 0;
    for (let i = 0; i < clean.length; i++) {
      hash = (hash * 31 + clean.charCodeAt(i)) | 0;
    }
    const color = AVATAR_COLORS[Math.abs(hash) % AVATAR_COLORS.length];
    const div = document.createElement("div");
    div.className = "entry-avatar";
    div.style.background = color;
    div.textContent = initial;
    return div;
  }

  function setMobileNavActive(activeId) {
    ["navVaultBtn", "mobileGenBtn", "navAuditBtn", "navSettingsBtn"].forEach((id) => {
      const btn = el(id);
      if (btn) btn.classList.toggle("active", id === activeId);
    });
  }


  async function writeWebClipboard(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(text);
      return;
    }
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    document.execCommand("copy");
    document.body.removeChild(ta);
  }

  let toastTimer = null;
  function showToast(msg) {
    const t = el("toast");
    t.textContent = msg;
    t.classList.remove("hidden");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => t.classList.add("hidden"), 2900);
  }

  // Custom in-app confirmation / password prompt dialog (avoids browser localhost popups)
  function showDialog({ title, message, confirmLabel = "Confirm", danger = false, inputLabel = null, inputType = "password", inputValue = "" }) {
    return new Promise((resolve) => {
      const modal = el("dialogModal");
      const inputWrap = el("dialogInputWrap");
      const input = el("dialogInput");
      const confirmBtn = el("dialogConfirmBtn");
      const cancelBtn = el("dialogCancelBtn");
      const closeBtn = el("dialogCloseBtn");

      el("dialogTitle").textContent = title;
      el("dialogMessage").textContent = message;
      confirmBtn.textContent = confirmLabel;
      confirmBtn.className = danger ? "btn btn-danger" : "btn btn-primary";

      if (inputLabel) {
        el("dialogInputLabel").textContent = inputLabel;
        inputWrap.classList.remove("hidden");
        input.type = inputType;
        input.value = inputValue;
      } else {
        inputWrap.classList.add("hidden");
      }

      modal.classList.remove("hidden");
      if (inputLabel) input.focus();

      const finish = (value) => {
        modal.classList.add("hidden");
        confirmBtn.onclick = null;
        cancelBtn.onclick = null;
        closeBtn.onclick = null;
        input.onkeydown = null;
        resolve(value);
      };

      confirmBtn.onclick = () => finish(inputLabel ? input.value : true);
      cancelBtn.onclick = () => finish(inputLabel ? null : false);
      closeBtn.onclick = () => finish(inputLabel ? null : false);
      input.onkeydown = (e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          finish(input.value);
        } else if (e.key === "Escape") {
          e.preventDefault();
          finish(null);
        }
      };
    });
  }

  function applyTheme(themeId) {
    const valid = THEMES.some((t) => t.id === themeId) ? themeId : "teal-dark";
    state.theme = valid;
    document.documentElement.setAttribute("data-theme", valid);
    localStorage.setItem("vaultkey-theme", valid);
  }

  function renderThemeGrid() {
    const grid = el("themeGrid");
    if (!grid) return;
    grid.innerHTML = "";
    THEMES.forEach((t) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "theme-swatch" + (state.theme === t.id ? " active" : "");
      const dot = document.createElement("span");
      dot.className = "swatch-dot";
      dot.style.background = t.color;
      const name = document.createElement("span");
      name.textContent = t.label;
      btn.appendChild(dot);
      btn.appendChild(name);
      btn.onclick = () => {
        applyTheme(t.id);
        renderThemeGrid();
        updateUnsavedBadge();
      };
      grid.appendChild(btn);
    });
  }

  function keyEventToShortcut(e) {
    const code = e.code || "";
    const ignoreKeys = [
      "ControlLeft", "ControlRight",
      "AltLeft", "AltRight",
      "ShiftLeft", "ShiftRight",
      "MetaLeft", "MetaRight",
    ];
    if (ignoreKeys.includes(code)) return null;

    const parts = [];
    if (e.ctrlKey) parts.push("Control");
    if (e.altKey) parts.push("Alt");
    if (e.shiftKey) parts.push("Shift");
    if (e.metaKey) parts.push("Super");

    let keyName = "";
    if (code.startsWith("Key")) keyName = code.slice(3);
    else if (code.startsWith("Digit")) keyName = code.slice(5);
    else if (code.startsWith("F") && /^F([1-9]|1[0-2])$/.test(code)) keyName = code;
    else if (["Space", "Backquote", "Minus", "Equal", "Slash", "Backslash", "Comma", "Period", "Semicolon", "Quote", "BracketLeft", "BracketRight", "Tab", "Enter", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(code)) {
      keyName = code;
    } else return null;

    if (parts.length === 0 && !/^F([1-9]|1[0-2])$/.test(keyName)) {
      return null;
    }

    parts.push(keyName);
    return parts.join("+");
  }

  function currentSettingsDraft() {
    return JSON.stringify({
      theme: state.theme,
      hotkey: state.recordedHotkey,
      generatorHotkey: state.recordedGenHotkey,
      autoLock: parseInt(el("autoLockInput").value, 10) || 25,
      clipboardClear: parseInt(el("clipboardClearInput").value, 10) || 0,
      auditStale: parseInt(el("auditStaleInput").value, 10) || 0,
      autostart: el("autostartCheckbox").checked,
      startMinimized: el("startMinimizedCheckbox").checked,
    });
  }

  function hasUnsavedSettings() {
    if (!state.settingsSnapshot) return false;
    return currentSettingsDraft() !== state.settingsSnapshot;
  }

  function updateUnsavedBadge() {
    const badge = el("unsavedSettingsBadge");
    if (!badge) return;
    const dirty = hasUnsavedSettings();
    badge.classList.toggle("hidden", !dirty);
    if (!dirty) {
      el("unsavedBanner").classList.add("hidden");
    }
  }

  function shakeSettingsModal() {
    const card = el("settingsModalCard");
    if (!card) return;
    card.classList.remove("shake");
    // Force reflow to restart animation every time
    void card.offsetWidth;
    card.classList.add("shake");
  }

  function stopHotkeyRecording() {
    state.recordingTarget = null;
    const disp = el("hotkeyDisplay");
    if (disp) {
      disp.classList.remove("recording");
      disp.textContent = state.recordedHotkey;
    }
    const gdisp = el("genHotkeyDisplay");
    if (gdisp) {
      gdisp.classList.remove("recording");
      gdisp.textContent = state.recordedGenHotkey;
    }
    const btn = el("recordHotkeyBtn");
    if (btn) btn.textContent = "Record";
    const gbtn = el("recordGenHotkeyBtn");
    if (gbtn) gbtn.textContent = "Record";
  }

  function startHotkeyRecording(target) {
    stopHotkeyRecording();
    state.recordingTarget = target;
    const disp = target === "generator" ? el("genHotkeyDisplay") : el("hotkeyDisplay");
    const btn = target === "generator" ? el("recordGenHotkeyBtn") : el("recordHotkeyBtn");
    if (disp) {
      disp.classList.add("recording");
      disp.textContent = "Press shortcut... (Esc to cancel)";
      disp.focus();
    }
    if (btn) btn.textContent = "Cancel";
  }

  applyTheme(state.theme);

  function renderAuthView() {
    el("authView").classList.remove("hidden");
    el("appView").classList.add("hidden");
    el("entryModal").classList.add("hidden");
    el("settingsModal").classList.add("hidden");
    el("auditModal").classList.add("hidden");
    el("masterPasswordInput").value = "";
    el("confirmPasswordInput").value = "";
    el("authError").textContent = "";

    if (state.exists) {
      el("authSubtitle").textContent = "Enter your master password to decrypt your local vault.";
      el("createWarning").classList.add("hidden");
      el("confirmPasswordField").classList.add("hidden");
      el("authSubmitBtn").textContent = "Unlock";
    } else {
      el("authSubtitle").textContent = "Create a local encrypted vault.";
      el("createWarning").classList.remove("hidden");
      el("confirmPasswordField").classList.remove("hidden");
      el("authSubmitBtn").textContent = "Create Vault";
    }
    el("masterPasswordInput").focus();
  }

  function renderAppView() {
    el("authView").classList.add("hidden");
    el("appView").classList.remove("hidden");
    el("statusHotkey").textContent = state.hotkey;
    el("statusGenHotkey").textContent = state.generatorHotkey;
    refreshEntries();
  }

  function applyStatus(status) {
    state.exists = status.exists;
    state.unlocked = status.unlocked;
    state.autoLockMinutes = status.auto_lock_minutes;
    state.clipboardClearSeconds = status.clipboard_clear_seconds;
    state.hotkey = status.hotkey || "Alt+A";
    state.generatorHotkey = status.generator_hotkey || "Alt+G";
    state.autostartEnabled = !!status.autostart_enabled;
    state.startMinimized = !!status.start_minimized;
    state.auditStaleDays = status.audit_stale_days ?? 180;
    state.recordedHotkey = state.hotkey;
    state.recordedGenHotkey = state.generatorHotkey;
    if (status.theme) applyTheme(status.theme);
    state.vaultPath = status.vault_path;
    state.isCustomVaultPath = !!status.is_custom_vault_path;
    const resetPathBtn = el("resetVaultPathBtn");
    if (resetPathBtn) resetPathBtn.classList.toggle("hidden", !state.isCustomVaultPath);
    state.isMobile = !!status.is_mobile;
    document.body.classList.toggle("is-mobile", state.isMobile);
    el("statusHotkey").textContent = state.hotkey;
    el("statusGenHotkey").textContent = state.generatorHotkey;
    if (state.unlocked) {
      renderAppView();
    } else {
      renderAuthView();
    }
  }

  function renderTags(tags, favoritesCount) {
    state.allTags = tags;
    const bar = el("tagBar");
    bar.innerHTML = "";

    const allChip = document.createElement("button");
    allChip.type = "button";
    allChip.className = "tag-chip" + (state.activeTag === "" && !state.favoritesOnly ? " active" : "");
    allChip.textContent = "All";
    allChip.onclick = () => {
      state.activeTag = "";
      state.favoritesOnly = false;
      refreshEntries();
    };
    bar.appendChild(allChip);

    const favChip = document.createElement("button");
    favChip.type = "button";
    favChip.className = "tag-chip" + (state.favoritesOnly ? " active" : "");
    favChip.textContent = `★ Favorites (${favoritesCount})`;
    favChip.onclick = () => {
      state.favoritesOnly = !state.favoritesOnly;
      refreshEntries();
    };
    bar.appendChild(favChip);

    tags.forEach((tag) => {
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = "tag-chip" + (state.activeTag.toLowerCase() === tag.toLowerCase() ? " active" : "");
      chip.textContent = `#${tag}`;
      chip.onclick = () => {
        state.activeTag = state.activeTag.toLowerCase() === tag.toLowerCase() ? "" : tag;
        refreshEntries();
      };
      bar.appendChild(chip);
    });
  }

  function renderEntries(entries, totalCount) {
    const list = el("entriesList");
    const empty = el("emptyState");
    list.innerHTML = "";
    el("statusCount").textContent = `Showing: ${entries.length} of ${totalCount}`;

    if (entries.length === 0) {
      empty.classList.remove("hidden");
      return;
    }
    empty.classList.add("hidden");

    entries.forEach((entry) => {
      const card = document.createElement("div");
      card.className = "entry-card";

      const starBtn = document.createElement("button");
      starBtn.type = "button";
      starBtn.className = "btn-star" + (entry.favorite ? " active" : "");
      starBtn.title = entry.favorite ? "Remove from favorites" : "Pin to favorites";
      starBtn.textContent = entry.favorite ? "★" : "☆";
      starBtn.onclick = async () => {
        try {
          await invoke("toggle_favorite", { id: entry.id });
          refreshEntries();
        } catch (e) {
          showToast(String(e));
        }
      };

      const info = document.createElement("div");
      info.className = "entry-info";

      const titleRow = document.createElement("div");
      titleRow.className = "entry-title-row";
      const title = document.createElement("div");
      title.className = "entry-title";
      title.textContent = entry.title;
      titleRow.appendChild(title);
      info.appendChild(titleRow);

      if (entry.username) {
        const user = document.createElement("div");
        user.className = "entry-user";
        user.textContent = entry.username;
        info.appendChild(user);
      }

      if ((entry.tags && entry.tags.length > 0) || entry.has_totp) {
        const tagsWrap = document.createElement("div");
        tagsWrap.className = "entry-tags";
        if (entry.has_totp) {
          const totpBadge = document.createElement("span");
          totpBadge.className = "mini-tag totp";
          totpBadge.textContent = "2FA";
          tagsWrap.appendChild(totpBadge);
        }
        (entry.tags || []).forEach((t) => {
          const span = document.createElement("span");
          span.className = "mini-tag";
          span.textContent = `#${t}`;
          tagsWrap.appendChild(span);
        });
        info.appendChild(tagsWrap);
      }

      const actions = document.createElement("div");
      actions.className = "entry-actions";

      if (entry.has_totp) {
        const totpBtn = document.createElement("button");
        totpBtn.className = "btn btn-sm";
        totpBtn.textContent = "2FA Code";
        totpBtn.onclick = async () => {
          try {
            const res = await invoke("copy_entry_totp", { id: entry.id });
            if (state.isMobile) await writeWebClipboard(res.code);
            showToast(`Code ${res.code} copied (${res.seconds_remaining}s left)`);
          } catch (e) {
            if (String(e).includes("USE_WEB_CLIPBOARD")) {
              try {
                const res = await invoke("get_entry_totp", { id: entry.id });
                await writeWebClipboard(res.code);
                showToast(`Code ${res.code} copied (${res.seconds_remaining}s left)`);
              } catch (err) {
                showToast(String(err));
              }
            } else {
              showToast(String(e));
            }
          }
        };
        actions.appendChild(totpBtn);
      }

      if (entry.username) {
        const copyUserBtn = document.createElement("button");
        copyUserBtn.className = "btn btn-sm";
        copyUserBtn.textContent = "Login";
        copyUserBtn.onclick = async () => {
          try {
            await invoke("copy_entry_username", { id: entry.id });
            showToast("Login copied");
          } catch (e) {
            if (String(e).includes("USE_WEB_CLIPBOARD")) {
              try {
                await writeWebClipboard(entry.username);
                showToast("Login copied");
              } catch (err) {
                showToast(String(err));
              }
            } else {
              showToast(String(e));
            }
          }
        };
        actions.appendChild(copyUserBtn);
      }

      const copyPwBtn = document.createElement("button");
      copyPwBtn.className = "btn btn-sm btn-primary";
      copyPwBtn.textContent = "Password";
      copyPwBtn.onclick = async () => {
        try {
          const clearSec = await invoke("copy_entry_password", { id: entry.id });
          if (clearSec > 0) {
            showToast(`Password copied (clears in ${clearSec}s)`);
          } else {
            showToast("Password copied");
          }
        } catch (e) {
          if (String(e).includes("USE_WEB_CLIPBOARD")) {
            try {
              const full = await invoke("get_entry", { id: entry.id });
              await writeWebClipboard(full.password);
              showToast("Password copied");
            } catch (err) {
              showToast(String(err));
            }
          } else {
            showToast(String(e));
          }
        }
      };
      actions.appendChild(copyPwBtn);

      const editBtn = document.createElement("button");
      editBtn.className = "btn btn-sm";
      editBtn.textContent = "Edit";
      editBtn.onclick = () => openEditModal(entry.id);
      actions.appendChild(editBtn);

      const delBtn = document.createElement("button");
      delBtn.className = "btn btn-sm btn-danger";
      delBtn.textContent = "Delete";
      delBtn.onclick = async () => {
        const ok = await showDialog({
          title: "Delete Entry",
          message: `Are you sure you want to delete "${entry.title}"? This action cannot be undone.`,
          confirmLabel: "Delete",
          danger: true,
        });
        if (!ok) return;
        try {
          await invoke("delete_entry", { id: entry.id });
          showToast("Entry deleted");
          refreshEntries();
        } catch (e) {
          showToast(String(e));
        }
      };
      actions.appendChild(delBtn);

      const head = document.createElement("div");
      head.className = "entry-head";
      head.appendChild(starBtn);
      head.appendChild(createEntryAvatar(entry.title));
      head.appendChild(info);
      card.appendChild(head);
      card.appendChild(actions);
      list.appendChild(card);
    });
  }

  async function refreshEntries() {
    if (!state.unlocked) return;
    try {
      const res = await invoke("list_entries", {
        query: el("searchInput").value || "",
        tag: state.activeTag || null,
        favoritesOnly: state.favoritesOnly,
      });
      renderTags(res.tags, res.favorites_count);
      renderEntries(res.entries, res.total_count);
    } catch (e) {
      showToast(String(e));
    }
  }

  function renderQuickTags() {
    const box = el("quickTagsBox");
    box.innerHTML = "";
    state.allTags.forEach((tag) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "quick-tag";
      btn.textContent = `+ #${tag}`;
      btn.onclick = () => {
        const input = el("entryTags");
        const existing = input.value
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean);
        if (!existing.some((x) => x.toLowerCase() === tag.toLowerCase())) {
          existing.push(tag);
          input.value = existing.join(", ");
        }
      };
      box.appendChild(btn);
    });
  }

  function updateStrengthUi(label, score) {
    el("strengthLabel").textContent = label;
    const fill = el("strengthFill");
    fill.style.width = `${score}%`;
    if (score < 35) fill.style.background = "var(--danger)";
    else if (score < 60) fill.style.background = "var(--warn)";
    else fill.style.background = "var(--accent)";
  }

  async function generatePasswordIntoInput() {
    el("entryError").textContent = "";
    try {
      const options = {
        length: parseInt(el("genLength").value, 10),
        lowercase: el("genLower").checked,
        uppercase: el("genUpper").checked,
        digits: el("genDigits").checked,
        symbols: el("genSymbols").checked,
        exclude_ambiguous: el("genExcludeAmbiguous").checked,
      };
      const res = await invoke("generate_password", { options });
      const pwInput = el("entryPassword");
      pwInput.value = res.password;
      pwInput.type = "text";
      el("toggleEntryPasswordBtn").textContent = "Hide";
      updateStrengthUi(res.strength_label, res.strength_score);
    } catch (e) {
      el("entryError").textContent = String(e);
    }
  }

  function openNewModal() {
    el("entryModalTitle").textContent = "New Entry";
    el("entryId").value = "";
    el("entryTitle").value = "";
    el("entryFavorite").checked = state.favoritesOnly;
    el("entryUsername").value = "";
    el("entryPassword").value = "";
    el("entryPassword").type = "password";
    el("toggleEntryPasswordBtn").textContent = "Show";
    el("entryTotp").value = "";
    el("entryTags").value = state.activeTag || "";
    el("entryUrl").value = "";
    el("entryNotes").value = "";
    el("entryError").textContent = "";
    updateStrengthUi("—", 0);
    renderQuickTags();
    el("entryModal").classList.remove("hidden");
    el("entryTitle").focus();
  }

  async function openEditModal(id) {
    try {
      const entry = await invoke("get_entry", { id });
      el("entryModalTitle").textContent = "Edit Entry";
      el("entryId").value = entry.id;
      el("entryTitle").value = entry.title;
      el("entryFavorite").checked = !!entry.favorite;
      el("entryUsername").value = entry.username;
      el("entryPassword").value = entry.password;
      el("entryPassword").type = "password";
      el("toggleEntryPasswordBtn").textContent = "Show";
      el("entryTotp").value = entry.totp_secret || "";
      el("entryTags").value = (entry.tags || []).join(", ");
      el("entryUrl").value = entry.url || "";
      el("entryNotes").value = entry.notes || "";
      el("entryError").textContent = "";
      updateStrengthUi("—", 0);
      renderQuickTags();
      el("entryModal").classList.remove("hidden");
    } catch (e) {
      showToast(String(e));
    }
  }

  function closeEntryModal() {
    el("entryModal").classList.add("hidden");
    el("entryPassword").value = "";
  }

  async function openAuditModal() {
    try {
      const report = await invoke("run_security_audit");
      el("auditScoreVal").textContent = `${report.score}%`;
      el("auditWeakCount").textContent = String(report.weak.length);
      el("auditReusedCount").textContent = String(report.reused.length);
      el("auditOldCount").textContent = String(report.old.length);

      const container = el("auditDetails");
      container.innerHTML = "";

      const addSection = (heading, items) => {
        if (!items || items.length === 0) return;
        const card = document.createElement("div");
        card.className = "section-card";
        const h = document.createElement("div");
        h.className = "section-title";
        h.textContent = `${heading} (${items.length})`;
        card.appendChild(h);

        items.forEach((item) => {
          const row = document.createElement("div");
          row.className = "audit-item";

          const left = document.createElement("div");
          const t = document.createElement("div");
          t.style.fontWeight = "600";
          t.textContent = item.title;
          const r = document.createElement("div");
          r.className = "audit-reason";
          r.textContent = (item.username ? `${item.username} · ` : "") + item.reason;
          left.appendChild(t);
          left.appendChild(r);

          const fixBtn = document.createElement("button");
          fixBtn.className = "btn btn-sm";
          fixBtn.textContent = "Fix";
          fixBtn.onclick = () => {
            el("auditModal").classList.add("hidden");
            openEditModal(item.id);
          };

          row.appendChild(left);
          row.appendChild(fixBtn);
          card.appendChild(row);
        });
        container.appendChild(card);
      };

      addSection("Weak Passwords", report.weak);
      addSection("Reused Passwords", report.reused);
      addSection(`Old Passwords (≥ ${state.auditStaleDays} days)`, report.old);

      if (report.weak.length === 0 && report.reused.length === 0 && report.old.length === 0) {
        const ok = document.createElement("div");
        ok.className = "empty-state";
        ok.style.padding = "24px 12px";
        ok.innerHTML = "<h3>All clear</h3><p>No weak, reused, or outdated passwords found.</p>";
        container.appendChild(ok);
      }

      if (report.without_2fa_count > 0) {
        const note = document.createElement("div");
        note.className = "audit-reason";
        note.style.marginTop = "8px";
        note.textContent = `Entries without 2FA/TOTP configured: ${report.without_2fa_count} of ${report.total_entries}.`;
        container.appendChild(note);
      }

      el("auditModal").classList.remove("hidden");
    } catch (e) {
      showToast(String(e));
    }
  }

  function openSettingsModal() {
    state.savedThemeBeforeSettings = state.theme;
    state.recordedHotkey = state.hotkey;
    state.recordedGenHotkey = state.generatorHotkey;
    stopHotkeyRecording();
    renderThemeGrid();
    el("autoLockInput").value = state.autoLockMinutes;
    el("clipboardClearInput").value = state.clipboardClearSeconds;
    el("auditStaleInput").value = state.auditStaleDays;
    el("autostartCheckbox").checked = state.autostartEnabled;
    el("startMinimizedCheckbox").checked = state.startMinimized;
    el("vaultPathDisplay").value = state.vaultPath;
    el("settingsError").textContent = "";
    el("changePwError").textContent = "";
    el("currMasterInput").value = "";
    el("newMasterInput").value = "";
    el("newMasterConfirmInput").value = "";
    el("unsavedBanner").classList.add("hidden");
    el("settingsModalCard").classList.remove("shake");
    state.settingsSnapshot = currentSettingsDraft();
    updateUnsavedBadge();
    el("settingsModal").classList.remove("hidden");
  }

  function forceCloseSettingsModal() {
    state.settingsSnapshot = null;
    stopHotkeyRecording();
    el("unsavedBanner").classList.add("hidden");
    el("settingsModalCard").classList.remove("shake");
    el("settingsModal").classList.add("hidden");
    setMobileNavActive("navVaultBtn");
  }

  function requestCloseSettingsModal() {
    if (hasUnsavedSettings()) {
      el("unsavedBanner").classList.remove("hidden");
      shakeSettingsModal();
      return;
    }
    forceCloseSettingsModal();
  }

  async function saveSettings({ closeAfter = false } = {}) {
    el("settingsError").textContent = "";
    try {
      const status = await invoke("update_settings", {
        input: {
          hotkey: state.recordedHotkey || "Alt+A",
          generator_hotkey: state.recordedGenHotkey || "Alt+G",
          auto_lock_minutes: parseInt(el("autoLockInput").value, 10) || 25,
          clipboard_clear_seconds: parseInt(el("clipboardClearInput").value, 10) || 0,
          audit_stale_days: parseInt(el("auditStaleInput").value, 10) || 0,
          autostart_enabled: el("autostartCheckbox").checked,
          start_minimized: el("startMinimizedCheckbox").checked,
          theme: state.theme,
        },
      });
      applyStatus(status);
      state.savedThemeBeforeSettings = status.theme || state.theme;
      state.settingsSnapshot = currentSettingsDraft();
      updateUnsavedBadge();
      showToast("Settings saved");
      if (closeAfter) forceCloseSettingsModal();
    } catch (err) {
      el("settingsError").textContent = String(err);
      shakeSettingsModal();
    }
  }

  // Auth form
  el("authForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    el("authError").textContent = "";
    const pw = el("masterPasswordInput").value;
    try {
      if (state.exists) {
        const status = await invoke("unlock_vault", { masterPassword: pw });
        applyStatus(status);
      } else {
        const confirmPw = el("confirmPasswordInput").value;
        if (pw !== confirmPw) {
          el("authError").textContent = "Passwords do not match";
          return;
        }
        const status = await invoke("create_vault", { masterPassword: pw });
        applyStatus(status);
      }
    } catch (err) {
      el("authError").textContent = String(err);
    }
  });

  // Mobile standalone Password Generator modal
  async function generateMobilePassword() {
    try {
      const options = {
        length: parseInt(el("mGenLength").value, 10),
        lowercase: el("mGenLower").checked,
        uppercase: el("mGenUpper").checked,
        digits: el("mGenDigits").checked,
        symbols: el("mGenSymbols").checked,
        exclude_ambiguous: el("mGenExcludeAmbiguous").checked,
      };
      const res = await invoke("generate_password", { options });
      el("mGenPassword").textContent = res.password;
      el("mGenStrengthLabel").textContent = res.strength_label;
      const fill = el("mGenStrengthFill");
      fill.style.width = `${res.strength_score}%`;
      if (res.strength_score < 35) fill.style.background = "var(--danger)";
      else if (res.strength_score < 60) fill.style.background = "var(--warn)";
      else fill.style.background = "var(--accent)";
    } catch (e) {
      showToast(String(e));
    }
  }

  const mGenBtn = el("mobileGenBtn");
  if (mGenBtn) {
    mGenBtn.addEventListener("click", () => {
      setMobileNavActive("mobileGenBtn");
      el("mobileGenModal").classList.remove("hidden");
      generateMobilePassword();
    });
  }
  const navVaultBtn = el("navVaultBtn");
  if (navVaultBtn) {
    navVaultBtn.addEventListener("click", () => {
      setMobileNavActive("navVaultBtn");
      el("mobileGenModal").classList.add("hidden");
      el("auditModal").classList.add("hidden");
      requestCloseSettingsModal();
    });
  }
  const navAuditBtn = el("navAuditBtn");
  if (navAuditBtn) {
    navAuditBtn.addEventListener("click", () => {
      setMobileNavActive("navAuditBtn");
      openAuditModal();
    });
  }
  const navSettingsBtn = el("navSettingsBtn");
  if (navSettingsBtn) {
    navSettingsBtn.addEventListener("click", () => {
      setMobileNavActive("navSettingsBtn");
      openSettingsModal();
    });
  }
  const closeMGenBtn = el("closeMobileGenBtn");
  if (closeMGenBtn) {
    closeMGenBtn.addEventListener("click", () => {
      el("mobileGenModal").classList.add("hidden");
      setMobileNavActive("navVaultBtn");
    });
  }
  const mGenLen = el("mGenLength");
  if (mGenLen) {
    mGenLen.addEventListener("input", () => {
      el("mGenLengthLabel").textContent = mGenLen.value;
      generateMobilePassword();
    });
  }
  ["mGenLower", "mGenUpper", "mGenDigits", "mGenSymbols", "mGenExcludeAmbiguous"].forEach((id) => {
    const node = el(id);
    if (node) node.addEventListener("change", generateMobilePassword);
  });
  const mGenRegen = el("mGenRegenBtn");
  if (mGenRegen) mGenRegen.addEventListener("click", generateMobilePassword);
  const mGenCopy = el("mGenCopyBtn");
  if (mGenCopy) {
    mGenCopy.addEventListener("click", async () => {
      const pw = el("mGenPassword").textContent;
      if (!pw || pw === "—") return;
      try {
        await writeWebClipboard(pw);
        showToast("Generated password copied");
      } catch (e) {
        showToast(String(e));
      }
    });
  }

  // Topbar actions
  el("searchInput").addEventListener("input", () => refreshEntries());
  el("newEntryBtn").addEventListener("click", openNewModal);
  el("auditBtn").addEventListener("click", openAuditModal);
  el("settingsBtn").addEventListener("click", openSettingsModal);
  el("lockBtn").addEventListener("click", async () => {
    const status = await invoke("lock_vault");
    applyStatus(status);
  });

  // Entry modal
  el("closeEntryModalBtn").addEventListener("click", closeEntryModal);
  el("cancelEntryBtn").addEventListener("click", closeEntryModal);
  el("toggleEntryPasswordBtn").addEventListener("click", () => {
    const pw = el("entryPassword");
    const hidden = pw.type === "password";
    pw.type = hidden ? "text" : "password";
    el("toggleEntryPasswordBtn").textContent = hidden ? "Hide" : "Show";
  });
  el("genLength").addEventListener("input", () => {
    el("genLengthLabel").textContent = el("genLength").value;
  });
  el("generateNowBtn").addEventListener("click", generatePasswordIntoInput);

  el("entryForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    el("entryError").textContent = "";
    const tags = el("entryTags")
      .value.split(",")
      .map((t) => t.trim())
      .filter(Boolean);

    try {
      await invoke("save_entry", {
        input: {
          id: el("entryId").value || null,
          title: el("entryTitle").value,
          username: el("entryUsername").value,
          password: el("entryPassword").value,
          url: el("entryUrl").value,
          notes: el("entryNotes").value,
          tags,
          totp_secret: el("entryTotp").value,
          favorite: el("entryFavorite").checked,
        },
      });
      closeEntryModal();
      showToast("Entry saved");
      refreshEntries();
    } catch (err) {
      el("entryError").textContent = String(err);
    }
  });

  // Audit modal
  el("closeAuditModalBtn").addEventListener("click", () => {
    el("auditModal").classList.add("hidden");
    setMobileNavActive("navVaultBtn");
  });

  // Settings modal & unsaved banner
  el("closeSettingsModalBtn").addEventListener("click", requestCloseSettingsModal);
  el("footerCloseSettingsBtn").addEventListener("click", requestCloseSettingsModal);
  el("settingsForm").addEventListener("submit", (e) => {
    e.preventDefault();
    saveSettings({ closeAfter: false });
  });

  el("unsavedSaveExitBtn").addEventListener("click", () => {
    saveSettings({ closeAfter: true });
  });
  el("unsavedDiscardExitBtn").addEventListener("click", () => {
    if (state.savedThemeBeforeSettings) applyTheme(state.savedThemeBeforeSettings);
    forceCloseSettingsModal();
  });
  el("unsavedCancelBtn").addEventListener("click", () => {
    el("unsavedBanner").classList.add("hidden");
  });

  el("changePwBtn").addEventListener("click", async () => {
    el("changePwError").textContent = "";
    const curr = el("currMasterInput").value;
    const next = el("newMasterInput").value;
    const confirmNext = el("newMasterConfirmInput").value;
    if (!curr || !next) {
      el("changePwError").textContent = "Fill in both password fields";
      return;
    }
    if (next !== confirmNext) {
      el("changePwError").textContent = "New passwords do not match";
      return;
    }
    try {
      await invoke("change_master_password", {
        currentPassword: curr,
        newPassword: next,
      });
      el("currMasterInput").value = "";
      el("newMasterInput").value = "";
      el("newMasterConfirmInput").value = "";
      showToast("Master password updated");
    } catch (err) {
      el("changePwError").textContent = String(err);
    }
  });


  const changeVaultPathBtn = el("changeVaultPathBtn");
  if (changeVaultPathBtn) {
    changeVaultPathBtn.addEventListener("click", async () => {
      const nextPath = await showDialog({
        title: "Change Vault Location",
        message: "Enter a folder or full .vlt file path (for example a Syncthing or Nextcloud folder). The vault will lock so you can unlock the new location safely.",
        confirmLabel: "Switch Location",
        inputLabel: "Folder or .vlt File Path",
        inputType: "text",
        inputValue: state.vaultPath || "",
      });
      if (!nextPath) return;
      try {
        const status = await invoke("set_custom_vault_path", { path: nextPath });
        forceCloseSettingsModal();
        applyStatus(status);
        showToast("Vault location updated");
      } catch (err) {
        showToast(String(err));
      }
    });
  }

  const resetVaultPathBtn = el("resetVaultPathBtn");
  if (resetVaultPathBtn) {
    resetVaultPathBtn.addEventListener("click", async () => {
      const ok = await showDialog({
        title: "Reset Vault Location",
        message: "Switch back to the default VaultKey data folder? Your custom .vlt file will NOT be deleted.",
        confirmLabel: "Reset",
      });
      if (!ok) return;
      try {
        const status = await invoke("reset_vault_path");
        forceCloseSettingsModal();
        applyStatus(status);
        showToast("Switched back to default vault path");
      } catch (err) {
        showToast(String(err));
      }
    });
  }

  el("openFolderBtn").addEventListener("click", async () => {
    try {
      await invoke("open_vault_folder");
    } catch (err) {
      showToast(String(err));
    }
  });

  el("backupVaultBtn").addEventListener("click", async () => {
    try {
      const path = await invoke("export_vault_backup");
      showToast(`Backup created: ${path.split(/[\\/]/).pop()}`);
    } catch (err) {
      showToast(String(err));
    }
  });

  el("exportCsvBtn").addEventListener("click", async () => {
    const ok = await showDialog({
      title: "Export Unencrypted CSV",
      message: "The exported CSV file is NOT encrypted. Store it securely and delete it after transferring your entries.",
      confirmLabel: "Export CSV",
      danger: true,
    });
    if (!ok) return;
    try {
      const path = await invoke("export_csv");
      showToast(`CSV saved: ${path.split(/[\\/]/).pop()}`);
    } catch (err) {
      showToast(String(err));
    }
  });

  el("importCsvBtn").addEventListener("click", () => {
    el("csvFileInput").value = "";
    el("csvFileInput").click();
  });

  el("csvFileInput").addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      const count = await invoke("import_csv", { csvText: text });
      showToast(`Imported entries from CSV: ${count}`);
      refreshEntries();
    } catch (err) {
      showToast(String(err));
    }
  });

  el("importVltBtn").addEventListener("click", () => {
    el("vltFileInput").value = "";
    el("vltFileInput").click();
  });

  el("vltFileInput").addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const backupPassword = await showDialog({
      title: "Import Encrypted Backup",
      message: `Enter the master password for "${file.name}".`,
      confirmLabel: "Import",
      inputLabel: "Backup Master Password",
    });
    if (!backupPassword) return;
    try {
      const buf = await file.arrayBuffer();
      const bytes = Array.from(new Uint8Array(buf));
      const count = await invoke("import_vault_backup", { bytes, backupPassword });
      showToast(`Imported entries from backup: ${count}`);
      refreshEntries();
    } catch (err) {
      showToast(String(err));
    }
  });

  // Hotkey recorders
  el("recordHotkeyBtn").addEventListener("click", () => {
    if (state.recordingTarget === "popup") stopHotkeyRecording();
    else startHotkeyRecording("popup");
  });
  el("hotkeyDisplay").addEventListener("click", () => {
    if (state.recordingTarget !== "popup") startHotkeyRecording("popup");
  });
  el("resetHotkeyBtn").addEventListener("click", () => {
    state.recordedHotkey = "Alt+A";
    stopHotkeyRecording();
    updateUnsavedBadge();
  });

  el("recordGenHotkeyBtn").addEventListener("click", () => {
    if (state.recordingTarget === "generator") stopHotkeyRecording();
    else startHotkeyRecording("generator");
  });
  el("genHotkeyDisplay").addEventListener("click", () => {
    if (state.recordingTarget !== "generator") startHotkeyRecording("generator");
  });
  el("resetGenHotkeyBtn").addEventListener("click", () => {
    state.recordedGenHotkey = "Alt+G";
    stopHotkeyRecording();
    updateUnsavedBadge();
  });

  ["autoLockInput", "clipboardClearInput", "auditStaleInput", "autostartCheckbox", "startMinimizedCheckbox"].forEach((id) => {
    const node = el(id);
    if (node) {
      node.addEventListener("input", updateUnsavedBadge);
      node.addEventListener("change", updateUnsavedBadge);
    }
  });

  window.addEventListener("keydown", (e) => {
    if (!state.recordingTarget) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") {
      stopHotkeyRecording();
      return;
    }
    const combo = keyEventToShortcut(e);
    if (combo) {
      if (state.recordingTarget === "generator") state.recordedGenHotkey = combo;
      else state.recordedHotkey = combo;
      stopHotkeyRecording();
      updateUnsavedBadge();
    }
  }, true);

  // Track user activity to reset auto-lock timer
  let lastTouch = 0;
  ["mousemove", "keydown", "click"].forEach((evt) => {
    window.addEventListener(evt, () => {
      if (!state.unlocked) return;
      const now = Date.now();
      if (now - lastTouch > 30000) {
        lastTouch = now;
        invoke("touch_activity").catch(() => {});
      }
    });
  });

  // Backend events
  listen("vault-locked", () => {
    state.unlocked = false;
    renderAuthView();
    showToast("Vault locked");
  });

  listen("vault-unlocked", async () => {
    const status = await invoke("get_status");
    applyStatus(status);
  });

  listen("vault-updated", () => {
    if (state.unlocked) refreshEntries();
  });

  listen("settings-updated", (event) => {
    if (event.payload && typeof event.payload === "object") {
      if (event.payload.hotkey) {
        state.hotkey = String(event.payload.hotkey);
        state.recordedHotkey = state.hotkey;
        el("statusHotkey").textContent = state.hotkey;
      }
      if (event.payload.generator_hotkey) {
        state.generatorHotkey = String(event.payload.generator_hotkey);
        state.recordedGenHotkey = state.generatorHotkey;
        el("statusGenHotkey").textContent = state.generatorHotkey;
      }
      if (event.payload.theme) {
        applyTheme(String(event.payload.theme));
      }
    }
  });

  invoke("get_status").then(applyStatus).catch((e) => {
    el("authError").textContent = String(e);
  });
})();
