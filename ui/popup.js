(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;

  const searchInput = document.getElementById("popupSearch");
  const listEl = document.getElementById("popupList");
  const lockedEl = document.getElementById("popupLocked");
  const statusEl = document.getElementById("popupStatus");
  const hotkeyEl = document.getElementById("popupHotkey");
  const unlockBtn = document.getElementById("popupUnlockBtn");

  let entries = [];
  let selectedIndex = 0;

  async function refresh() {
    try {
      const status = await invoke("get_status");
      hotkeyEl.textContent = status.hotkey || "Alt+A";
      if (!status.unlocked) {
        listEl.classList.add("hidden");
        lockedEl.classList.remove("hidden");
        searchInput.disabled = true;
        return;
      }
      lockedEl.classList.add("hidden");
      listEl.classList.remove("hidden");
      searchInput.disabled = false;

      const res = await invoke("list_entries", {
        query: searchInput.value || "",
        tag: null,
        favoritesOnly: false,
      });
      entries = res.entries;
      selectedIndex = 0;
      render();
    } catch (e) {
      statusEl.textContent = String(e);
    }
  }

  function render() {
    listEl.innerHTML = "";
    if (entries.length === 0) {
      const empty = document.createElement("div");
      empty.className = "empty-state";
      empty.style.padding = "32px 16px";
      empty.textContent = "Ничего не найдено";
      listEl.appendChild(empty);
      return;
    }

    entries.forEach((entry, idx) => {
      const item = document.createElement("div");
      item.className = "popup-item" + (idx === selectedIndex ? " selected" : "");
      item.onclick = () => copyPassword(entry.id);

      const left = document.createElement("div");
      left.className = "entry-info";

      const title = document.createElement("div");
      title.className = "entry-title";
      title.textContent = (entry.favorite ? "★ " : "") + entry.title;
      left.appendChild(title);

      const sub = document.createElement("div");
      sub.className = "entry-user";
      const tagsText = entry.tags && entry.tags.length ? " · " + entry.tags.map((t) => `#${t}`).join(" ") : "";
      sub.textContent = (entry.username || "Без логина") + tagsText;
      left.appendChild(sub);

      const right = document.createElement("div");
      right.className = "entry-actions";

      if (entry.has_totp) {
        const totpBtn = document.createElement("button");
        totpBtn.className = "btn btn-sm";
        totpBtn.textContent = "2FA";
        totpBtn.onclick = async (ev) => {
          ev.stopPropagation();
          try {
            const res = await invoke("copy_entry_totp", { id: entry.id });
            statusEl.textContent = `Код ${res.code} скопирован (${res.seconds_remaining} сек.)`;
          } catch (e) {
            statusEl.textContent = String(e);
          }
        };
        right.appendChild(totpBtn);
      }

      if (entry.username) {
        const userBtn = document.createElement("button");
        userBtn.className = "btn btn-sm";
        userBtn.textContent = "Логин";
        userBtn.onclick = async (ev) => {
          ev.stopPropagation();
          await invoke("copy_entry_username", { id: entry.id });
          statusEl.textContent = "Логин скопирован";
        };
        right.appendChild(userBtn);
      }

      const pwBtn = document.createElement("button");
      pwBtn.className = "btn btn-sm btn-primary";
      pwBtn.textContent = "Пароль";
      pwBtn.onclick = (ev) => {
        ev.stopPropagation();
        copyPassword(entry.id);
      };
      right.appendChild(pwBtn);

      item.appendChild(left);
      item.appendChild(right);
      listEl.appendChild(item);
    });
  }

  async function copyPassword(id) {
    try {
      await invoke("copy_entry_password", { id });
      await invoke("hide_popup");
    } catch (e) {
      statusEl.textContent = String(e);
    }
  }

  searchInput.addEventListener("input", refresh);

  window.addEventListener("keydown", async (e) => {
    if (e.key === "Escape") {
      await invoke("hide_popup");
      return;
    }
    if (entries.length === 0) return;

    if (e.key === "ArrowDown") {
      e.preventDefault();
      selectedIndex = (selectedIndex + 1) % entries.length;
      render();
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      selectedIndex = (selectedIndex - 1 + entries.length) % entries.length;
      render();
    } else if (e.key === "Enter") {
      e.preventDefault();
      copyPassword(entries[selectedIndex].id);
    }
  });

  unlockBtn.addEventListener("click", async () => {
    await invoke("hide_popup");
    await invoke("show_main_and_focus");
  });

  listen("popup-opened", () => {
    searchInput.value = "";
    statusEl.textContent = "Enter — скопировать пароль · ↑↓ — выбор";
    refresh().then(() => {
      if (!searchInput.disabled) searchInput.focus();
    });
  });

  listen("vault-locked", refresh);
  listen("vault-unlocked", refresh);
  listen("vault-updated", refresh);
  listen("settings-updated", refresh);

  refresh();
})();
