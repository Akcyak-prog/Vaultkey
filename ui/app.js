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
    autostartEnabled: false,
    startMinimized: false,
    auditStaleDays: 180,
    vaultPath: "",
  };

  const el = (id) => document.getElementById(id);

  let toastTimer = null;
  function showToast(msg) {
    const t = el("toast");
    t.textContent = msg;
    t.classList.remove("hidden");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => t.classList.add("hidden"), 2900);
  }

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
      el("authSubtitle").textContent = "Введите мастер-пароль, чтобы расшифровать локальное хранилище.";
      el("createWarning").classList.add("hidden");
      el("confirmPasswordField").classList.add("hidden");
      el("authSubmitBtn").textContent = "Разблокировать";
    } else {
      el("authSubtitle").textContent = "Создайте локальное зашифрованное хранилище.";
      el("createWarning").classList.remove("hidden");
      el("confirmPasswordField").classList.remove("hidden");
      el("authSubmitBtn").textContent = "Создать хранилище";
    }
    el("masterPasswordInput").focus();
  }

  function renderAppView() {
    el("authView").classList.add("hidden");
    el("appView").classList.remove("hidden");
    el("statusHotkey").textContent = state.hotkey;
    refreshEntries();
  }

  function applyStatus(status) {
    state.exists = status.exists;
    state.unlocked = status.unlocked;
    state.autoLockMinutes = status.auto_lock_minutes;
    state.clipboardClearSeconds = status.clipboard_clear_seconds;
    state.hotkey = status.hotkey || "Alt+A";
    state.autostartEnabled = !!status.autostart_enabled;
    state.startMinimized = !!status.start_minimized;
    state.auditStaleDays = status.audit_stale_days ?? 180;
    state.vaultPath = status.vault_path;
    el("statusHotkey").textContent = state.hotkey;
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
    allChip.textContent = "Все";
    allChip.onclick = () => {
      state.activeTag = "";
      state.favoritesOnly = false;
      refreshEntries();
    };
    bar.appendChild(allChip);

    const favChip = document.createElement("button");
    favChip.type = "button";
    favChip.className = "tag-chip" + (state.favoritesOnly ? " active" : "");
    favChip.textContent = `★ Избранное (${favoritesCount})`;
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
    el("statusCount").textContent = `Показано: ${entries.length} из ${totalCount}`;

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
      starBtn.title = entry.favorite ? "Убрать из избранного" : "Закрепить в избранном";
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
        totpBtn.textContent = "2FA код";
        totpBtn.onclick = async () => {
          try {
            const res = await invoke("copy_entry_totp", { id: entry.id });
            showToast(`Код ${res.code} скопирован (ещё ${res.seconds_remaining} сек.)`);
          } catch (e) {
            showToast(String(e));
          }
        };
        actions.appendChild(totpBtn);
      }

      if (entry.username) {
        const copyUserBtn = document.createElement("button");
        copyUserBtn.className = "btn btn-sm";
        copyUserBtn.textContent = "Логин";
        copyUserBtn.onclick = async () => {
          try {
            await invoke("copy_entry_username", { id: entry.id });
            showToast("Логин скопирован");
          } catch (e) {
            showToast(String(e));
          }
        };
        actions.appendChild(copyUserBtn);
      }

      const copyPwBtn = document.createElement("button");
      copyPwBtn.className = "btn btn-sm btn-primary";
      copyPwBtn.textContent = "Пароль";
      copyPwBtn.onclick = async () => {
        try {
          const clearSec = await invoke("copy_entry_password", { id: entry.id });
          if (clearSec > 0) {
            showToast(`Пароль скопирован (очистится через ${clearSec} сек.)`);
          } else {
            showToast("Пароль скопирован");
          }
        } catch (e) {
          showToast(String(e));
        }
      };
      actions.appendChild(copyPwBtn);

      const editBtn = document.createElement("button");
      editBtn.className = "btn btn-sm";
      editBtn.textContent = "Изм.";
      editBtn.onclick = () => openEditModal(entry.id);
      actions.appendChild(editBtn);

      const delBtn = document.createElement("button");
      delBtn.className = "btn btn-sm btn-danger";
      delBtn.textContent = "Удалить";
      delBtn.onclick = async () => {
        if (!confirm(`Удалить запись «${entry.title}»?`)) return;
        try {
          await invoke("delete_entry", { id: entry.id });
          showToast("Запись удалена");
          refreshEntries();
        } catch (e) {
          showToast(String(e));
        }
      };
      actions.appendChild(delBtn);

      card.appendChild(starBtn);
      card.appendChild(info);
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
    if (score < 35) {
      fill.style.background = "#f87171";
    } else if (score < 60) {
      fill.style.background = "#fbbf24";
    } else {
      fill.style.background = "#2dd4bf";
    }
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
      el("toggleEntryPasswordBtn").textContent = "Скрыть";
      updateStrengthUi(res.strength_label, res.strength_score);
    } catch (e) {
      el("entryError").textContent = String(e);
    }
  }

  function openNewModal() {
    el("entryModalTitle").textContent = "Новая запись";
    el("entryId").value = "";
    el("entryTitle").value = "";
    el("entryFavorite").checked = state.favoritesOnly;
    el("entryUsername").value = "";
    el("entryPassword").value = "";
    el("entryPassword").type = "password";
    el("toggleEntryPasswordBtn").textContent = "Показать";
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
      el("entryModalTitle").textContent = "Редактирование записи";
      el("entryId").value = entry.id;
      el("entryTitle").value = entry.title;
      el("entryFavorite").checked = !!entry.favorite;
      el("entryUsername").value = entry.username;
      el("entryPassword").value = entry.password;
      el("entryPassword").type = "password";
      el("toggleEntryPasswordBtn").textContent = "Показать";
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
          fixBtn.textContent = "Исправить";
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

      addSection("Слабые пароли", report.weak);
      addSection("Повторяющиеся пароли", report.reused);
      addSection(`Давно не менялись (≥ ${state.auditStaleDays} дн.)`, report.old);

      if (report.weak.length === 0 && report.reused.length === 0 && report.old.length === 0) {
        const ok = document.createElement("div");
        ok.className = "empty-state";
        ok.style.padding = "24px 12px";
        ok.innerHTML = "<h3>Всё отлично</h3><p>Слабых, повторяющихся и устаревших паролей не найдено.</p>";
        container.appendChild(ok);
      }

      if (report.without_2fa_count > 0) {
        const note = document.createElement("div");
        note.className = "audit-reason";
        note.style.marginTop = "8px";
        note.textContent = `Записей без настроенного 2FA/TOTP: ${report.without_2fa_count} из ${report.total_entries}.`;
        container.appendChild(note);
      }

      el("auditModal").classList.remove("hidden");
    } catch (e) {
      showToast(String(e));
    }
  }

  function openSettingsModal() {
    el("hotkeyInput").value = state.hotkey;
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
    el("settingsModal").classList.remove("hidden");
  }

  function closeSettingsModal() {
    el("settingsModal").classList.add("hidden");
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
          el("authError").textContent = "Пароли не совпадают";
          return;
        }
        const status = await invoke("create_vault", { masterPassword: pw });
        applyStatus(status);
      }
    } catch (err) {
      el("authError").textContent = String(err);
    }
  });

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
    el("toggleEntryPasswordBtn").textContent = hidden ? "Скрыть" : "Показать";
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
      showToast("Запись сохранена");
      refreshEntries();
    } catch (err) {
      el("entryError").textContent = String(err);
    }
  });

  // Audit modal
  el("closeAuditModalBtn").addEventListener("click", () => {
    el("auditModal").classList.add("hidden");
  });

  // Settings modal
  el("closeSettingsModalBtn").addEventListener("click", closeSettingsModal);

  el("settingsForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    el("settingsError").textContent = "";
    try {
      const status = await invoke("update_settings", {
        input: {
          hotkey: el("hotkeyInput").value.trim() || "Alt+A",
          auto_lock_minutes: parseInt(el("autoLockInput").value, 10) || 25,
          clipboard_clear_seconds: parseInt(el("clipboardClearInput").value, 10) || 0,
          audit_stale_days: parseInt(el("auditStaleInput").value, 10) || 0,
          autostart_enabled: el("autostartCheckbox").checked,
          start_minimized: el("startMinimizedCheckbox").checked,
        },
      });
      applyStatus(status);
      showToast("Настройки сохранены");
    } catch (err) {
      el("settingsError").textContent = String(err);
    }
  });

  el("changePwBtn").addEventListener("click", async () => {
    el("changePwError").textContent = "";
    const curr = el("currMasterInput").value;
    const next = el("newMasterInput").value;
    const confirmNext = el("newMasterConfirmInput").value;
    if (!curr || !next) {
      el("changePwError").textContent = "Заполните оба поля паролей";
      return;
    }
    if (next !== confirmNext) {
      el("changePwError").textContent = "Новые пароли не совпадают";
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
      showToast("Мастер-пароль успешно изменён");
    } catch (err) {
      el("changePwError").textContent = String(err);
    }
  });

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
      showToast(`Бэкап создан: ${path.split(/[\\/]/).pop()}`);
    } catch (err) {
      showToast(String(err));
    }
  });

  el("exportCsvBtn").addEventListener("click", async () => {
    if (!confirm("CSV-файл не зашифрован. Храните его аккуратно и удалите после переноса. Продолжить?")) {
      return;
    }
    try {
      const path = await invoke("export_csv");
      showToast(`CSV сохранён: ${path.split(/[\\/]/).pop()}`);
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
      showToast(`Импортировано записей из CSV: ${count}`);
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
    const backupPassword = prompt("Введите мастер-пароль от выбранной резервной копии .vlt:");
    if (!backupPassword) return;
    try {
      const buf = await file.arrayBuffer();
      const bytes = Array.from(new Uint8Array(buf));
      const count = await invoke("import_vault_backup", { bytes, backupPassword });
      showToast(`Импортировано записей из копии: ${count}`);
      refreshEntries();
    } catch (err) {
      showToast(String(err));
    }
  });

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
    showToast("Хранилище заблокировано");
  });

  listen("vault-unlocked", async () => {
    const status = await invoke("get_status");
    applyStatus(status);
  });

  listen("vault-updated", () => {
    if (state.unlocked) refreshEntries();
  });

  listen("settings-updated", (event) => {
    if (event.payload) {
      state.hotkey = String(event.payload);
      el("statusHotkey").textContent = state.hotkey;
    }
  });

  invoke("get_status").then(applyStatus).catch((e) => {
    el("authError").textContent = String(e);
  });
})();
