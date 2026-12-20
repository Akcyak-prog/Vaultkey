(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const state = {
    exists: false,
    unlocked: false,
    activeTag: "",
    allTags: [],
    autoLockMinutes: 25,
    clipboardClearSeconds: 30,
    vaultPath: "",
  };

  const el = (id) => document.getElementById(id);

  let toastTimer = null;
  function showToast(msg) {
    const t = el("toast");
    t.textContent = msg;
    t.classList.remove("hidden");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => t.classList.add("hidden"), 2600);
  }

  function renderAuthView() {
    el("authView").classList.remove("hidden");
    el("appView").classList.add("hidden");
    el("entryModal").classList.add("hidden");
    el("settingsModal").classList.add("hidden");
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
    refreshEntries();
  }

  function applyStatus(status) {
    state.exists = status.exists;
    state.unlocked = status.unlocked;
    state.autoLockMinutes = status.auto_lock_minutes;
    state.clipboardClearSeconds = status.clipboard_clear_seconds;
    state.vaultPath = status.vault_path;
    if (state.unlocked) {
      renderAppView();
    } else {
      renderAuthView();
    }
  }

  function renderTags(tags) {
    state.allTags = tags;
    const bar = el("tagBar");
    bar.innerHTML = "";

    const allChip = document.createElement("button");
    allChip.type = "button";
    allChip.className = "tag-chip" + (state.activeTag === "" ? " active" : "");
    allChip.textContent = "Все";
    allChip.onclick = () => {
      state.activeTag = "";
      refreshEntries();
    };
    bar.appendChild(allChip);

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

      const info = document.createElement("div");
      info.className = "entry-info";

      const title = document.createElement("div");
      title.className = "entry-title";
      title.textContent = entry.title;
      info.appendChild(title);

      if (entry.username) {
        const user = document.createElement("div");
        user.className = "entry-user";
        user.textContent = entry.username;
        info.appendChild(user);
      }

      if (entry.tags && entry.tags.length > 0) {
        const tagsWrap = document.createElement("div");
        tagsWrap.className = "entry-tags";
        entry.tags.forEach((t) => {
          const span = document.createElement("span");
          span.className = "mini-tag";
          span.textContent = `#${t}`;
          tagsWrap.appendChild(span);
        });
        info.appendChild(tagsWrap);
      }

      const actions = document.createElement("div");
      actions.className = "entry-actions";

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
      });
      renderTags(res.tags);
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
    el("entryUsername").value = "";
    el("entryPassword").value = "";
    el("entryPassword").type = "password";
    el("toggleEntryPasswordBtn").textContent = "Показать";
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
      el("entryUsername").value = entry.username;
      el("entryPassword").value = entry.password;
      el("entryPassword").type = "password";
      el("toggleEntryPasswordBtn").textContent = "Показать";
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

  function openSettingsModal() {
    el("autoLockInput").value = state.autoLockMinutes;
    el("clipboardClearInput").value = state.clipboardClearSeconds;
    el("vaultPathDisplay").value = state.vaultPath;
    el("settingsModal").classList.remove("hidden");
  }

  function closeSettingsModal() {
    el("settingsModal").classList.add("hidden");
  }

  // Event bindings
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

  el("searchInput").addEventListener("input", () => refreshEntries());
  el("newEntryBtn").addEventListener("click", openNewModal);
  el("settingsBtn").addEventListener("click", openSettingsModal);
  el("lockBtn").addEventListener("click", async () => {
    const status = await invoke("lock_vault");
    applyStatus(status);
  });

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
        },
      });
      closeEntryModal();
      showToast("Запись сохранена");
      refreshEntries();
    } catch (err) {
      el("entryError").textContent = String(err);
    }
  });

  el("closeSettingsModalBtn").addEventListener("click", closeSettingsModal);
  el("cancelSettingsBtn").addEventListener("click", closeSettingsModal);

  el("settingsForm").addEventListener("submit", async (e) => {
    e.preventDefault();
    try {
      const status = await invoke("update_settings", {
        autoLockMinutes: parseInt(el("autoLockInput").value, 10) || 25,
        clipboardClearSeconds: parseInt(el("clipboardClearInput").value, 10) || 0,
      });
      state.autoLockMinutes = status.auto_lock_minutes;
      state.clipboardClearSeconds = status.clipboard_clear_seconds;
      closeSettingsModal();
      showToast("Настройки сохранены");
    } catch (err) {
      showToast(String(err));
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
      showToast(`Копия создана: ${path.split(/[\\/]/).pop()}`);
    } catch (err) {
      showToast(String(err));
    }
  });

  // Track user activity to reset auto-lock timer (throttled)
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

  // Initial load
  invoke("get_status").then(applyStatus).catch((e) => {
    el("authError").textContent = String(e);
  });
})();
