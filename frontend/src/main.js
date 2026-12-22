const TOKEN_KEY = "agent-supports-admin-token";
const MASK = "••••••••";

const state = {
  token: sessionStorage.getItem(TOKEN_KEY) || "",
  agents: [],
  selectedId: null,
  draft: emptyDraft(),
  logs: [],
  error: "",
  notice: "",
};

function emptyDraft() {
  return {
    id: null,
    name: "",
    description: "",
    secrets: [{ key: "", value: "", stored: false, originalKey: "" }],
  };
}

function api(path, options = {}) {
  const headers = { ...(options.headers || {}) };
  if (state.token) {
    headers.Authorization = `Bearer ${state.token}`;
  }
  if (options.body && !headers["Content-Type"]) {
    headers["Content-Type"] = "application/json";
  }
  return fetch(path, { ...options, headers }).then(async (res) => {
    if (res.status === 204) {
      return null;
    }
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      const err = new Error(data.error || `request failed (${res.status})`);
      err.status = res.status;
      throw err;
    }
    return data;
  });
}

function render() {
  const app = document.getElementById("app");
  if (!state.token) {
    app.innerHTML = loginView();
    bindLogin();
    return;
  }
  app.innerHTML = adminView();
  bindAdmin();
}

function loginView() {
  return `
    <div class="login-wrap">
      <form class="card login-card" id="login-form">
        <div class="brand">
          <img class="logo" src="/logo-key.svg" alt="Key logo" />
          <h1>Agent Supports</h1>
        </div>
        <p class="muted">Sign in to view and edit agents.</p>
        <label for="password">Admin password</label>
        <input id="password" name="password" type="password" autocomplete="current-password" required />
        <div class="actions">
          <button class="btn-primary" type="submit">Log in</button>
        </div>
        ${state.error ? `<p class="error">${escapeHtml(state.error)}</p>` : ""}
      </form>
    </div>
  `;
}

function adminView() {
  const items = state.agents
    .map(
      (agent) => `
        <button class="agent-item ${agent.id === state.selectedId ? "active" : ""}" data-id="${agent.id}" type="button">
          <strong>${escapeHtml(agent.name)}</strong>
          <div class="muted">${agent.secret_keys.length} secret${agent.secret_keys.length === 1 ? "" : "s"}</div>
        </button>
      `,
    )
    .join("");

  const secretRows = state.draft.secrets
    .map((row, index) => {
      const placeholder = row.stored && !row.value ? MASK : "value";
      return `
        <div class="secret-row">
          <input data-secret-key="${index}" placeholder="key" value="${escapeAttr(row.key)}" />
          <input data-secret-value="${index}" type="password" autocomplete="new-password" placeholder="${placeholder}" value="${escapeAttr(row.value)}" />
          <button class="btn-ghost" type="button" data-copy-secret="${index}">Copy</button>
          <button class="btn-ghost" type="button" data-remove-secret="${index}">Remove</button>
        </div>
      `;
    })
    .join("");

  return `
    <div class="shell">
      <div class="topbar">
        <div class="brand">
          <img class="logo" src="/logo-key.svg" alt="Key logo" />
          <div>
            <h1>Agents</h1>
            <p class="muted">Secrets stay hidden. Use Copy when you need a value.</p>
          </div>
        </div>
        <div class="actions">
          <button class="btn-ghost" id="new-agent" type="button">New agent</button>
          <button class="btn-ghost" id="logout" type="button">Log out</button>
        </div>
      </div>
      <div class="layout">
        <aside class="card list">
          <h2>Directory</h2>
          ${items || `<p class="muted">No agents yet.</p>`}
        </aside>
        <section class="card editor">
          <h2>${state.draft.id ? "Edit agent" : "New agent"}</h2>
          <form id="agent-form">
            <label for="name">Name</label>
            <input id="name" value="${escapeAttr(state.draft.name)}" required />
            <label for="description">Description</label>
            <textarea id="description">${escapeHtml(state.draft.description)}</textarea>
            ${
              state.draft.id
                ? `<label>Agent token</label>
            <div class="secret-row">
              <input type="password" value="" placeholder="${MASK}" disabled />
              <button class="btn-ghost" id="copy-token" type="button">Copy token</button>
            </div>`
                : ""
            }
            <label>Secrets</label>
            <p class="muted">Saved values are masked. Leave a saved field blank to keep it, or type a new value to replace it.</p>
            ${secretRows}
            <button class="btn-ghost" id="add-secret" type="button">Add secret</button>
            <div class="actions">
              <button class="btn-primary" type="submit">${state.draft.id ? "Save changes" : "Create agent"}</button>
              ${state.draft.id ? `<button class="btn-danger" id="delete-agent" type="button">Delete</button>` : ""}
            </div>
            ${state.error ? `<p class="error">${escapeHtml(state.error)}</p>` : ""}
            ${state.notice ? `<p class="ok">${escapeHtml(state.notice)}</p>` : ""}
          </form>
          <div class="logs">
            <h3>Operation logs</h3>
            ${
              state.logs.length
                ? `<table>
                    <thead><tr><th>Time</th><th>Actor</th><th>Action</th><th>Target</th></tr></thead>
                    <tbody>
                      ${state.logs
                        .map(
                          (log) => `<tr>
                            <td>${escapeHtml(log.created_at)}</td>
                            <td>${escapeHtml(log.actor)}</td>
                            <td>${escapeHtml(log.action)}</td>
                            <td>${escapeHtml(log.target)}</td>
                          </tr>`,
                        )
                        .join("")}
                    </tbody>
                  </table>`
                : `<p class="muted">${state.draft.id ? "No logs for this agent yet." : "Select an agent to view its logs."}</p>`
            }
          </div>
        </section>
      </div>
    </div>
  `;
}

function bindLogin() {
  document.getElementById("login-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    state.error = "";
    const password = document.getElementById("password").value;
    try {
      const result = await api("/api/admin/login", {
        method: "POST",
        body: JSON.stringify({ password }),
      });
      state.token = result.token;
      sessionStorage.setItem(TOKEN_KEY, state.token);
      await loadAgents();
    } catch (err) {
      state.error = err.status === 401 ? "Invalid password" : err.message;
      render();
    }
  });
}

function bindAdmin() {
  document.getElementById("logout").addEventListener("click", async () => {
    try {
      await api("/api/admin/logout", { method: "POST" });
    } catch {
      // Session may already be gone.
    }
    sessionStorage.removeItem(TOKEN_KEY);
    state.token = "";
    state.agents = [];
    state.selectedId = null;
    state.draft = emptyDraft();
    render();
  });

  document.getElementById("new-agent").addEventListener("click", () => {
    state.selectedId = null;
    state.draft = emptyDraft();
    state.logs = [];
    state.error = "";
    state.notice = "";
    render();
  });

  document.querySelectorAll(".agent-item").forEach((button) => {
    button.addEventListener("click", () => selectAgent(button.dataset.id));
  });

  document.getElementById("add-secret").addEventListener("click", () => {
    readDraftFromForm();
    state.draft.secrets.push({ key: "", value: "", stored: false, originalKey: "" });
    render();
  });

  document.querySelectorAll("[data-remove-secret]").forEach((button) => {
    button.addEventListener("click", () => {
      readDraftFromForm();
      const index = Number(button.dataset.removeSecret);
      state.draft.secrets.splice(index, 1);
      if (state.draft.secrets.length === 0) {
        state.draft.secrets.push({ key: "", value: "", stored: false, originalKey: "" });
      }
      render();
    });
  });

  document.querySelectorAll("[data-copy-secret]").forEach((button) => {
    button.addEventListener("click", () => copySecret(Number(button.dataset.copySecret)));
  });

  const copyToken = document.getElementById("copy-token");
  if (copyToken) {
    copyToken.addEventListener("click", copyAgentToken);
  }

  const deleteBtn = document.getElementById("delete-agent");
  if (deleteBtn) {
    deleteBtn.addEventListener("click", async () => {
      if (!state.draft.id || !confirm("Delete this agent?")) {
        return;
      }
      try {
        await api(`/api/admin/agents/${state.draft.id}`, { method: "DELETE" });
        state.notice = "Agent deleted";
        state.selectedId = null;
        state.draft = emptyDraft();
        await loadAgents();
      } catch (err) {
        handleAuthError(err);
      }
    });
  }

  document.getElementById("agent-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    readDraftFromForm();
    const secrets = {};
    for (const row of state.draft.secrets) {
      const key = row.key.trim();
      if (!key) continue;
      if (row.stored && !row.value && key === row.originalKey) {
        secrets[key] = null;
        continue;
      }
      if (!row.value) {
        state.error = `Enter a value for ${key}, or leave the saved secret unchanged.`;
        state.notice = "";
        render();
        return;
      }
      secrets[key] = row.value;
    }
    const payload = {
      name: state.draft.name,
      description: state.draft.description,
      secrets,
    };
    try {
      const saved = state.draft.id
        ? await api(`/api/admin/agents/${state.draft.id}`, {
            method: "PUT",
            body: JSON.stringify(payload),
          })
        : await api("/api/admin/agents", {
            method: "POST",
            body: JSON.stringify(payload),
          });
      state.notice = state.draft.id
        ? "Agent updated"
        : "Agent created. Copy the agent token to connect this agent.";
      state.error = "";
      await loadAgents(saved.id || saved.agent?.id);
    } catch (err) {
      handleAuthError(err);
    }
  });
}

function readDraftFromForm() {
  state.draft.name = document.getElementById("name").value;
  state.draft.description = document.getElementById("description").value;
  state.draft.secrets = state.draft.secrets.map((row, index) => ({
    key: document.querySelector(`[data-secret-key="${index}"]`)?.value || "",
    value: document.querySelector(`[data-secret-value="${index}"]`)?.value || "",
    stored: row.stored,
    originalKey: row.originalKey,
  }));
}

async function copyAgentToken() {
  if (!state.draft.id) return;
  try {
    const result = await api(`/api/admin/agents/${state.draft.id}/token`);
    await navigator.clipboard.writeText(result.token);
    state.notice = "Agent token copied";
    state.error = "";
    render();
  } catch (err) {
    handleAuthError(err);
  }
}

async function copySecret(index) {
  readDraftFromForm();
  const row = state.draft.secrets[index];
  try {
    let value = row.value;
    if (!value && row.stored && state.draft.id && row.originalKey) {
      const secret = await api(
        `/api/admin/agents/${state.draft.id}/secrets/${encodeURIComponent(row.originalKey)}`,
      );
      value = secret.value;
    }
    if (!value) {
      state.error = "Nothing to copy for this secret.";
      state.notice = "";
      render();
      return;
    }
    await navigator.clipboard.writeText(value);
    state.notice = "Secret copied";
    state.error = "";
    render();
  } catch (err) {
    handleAuthError(err);
  }
}

async function loadAgents(selectId = state.selectedId) {
  try {
    state.agents = await api("/api/admin/agents");
    if (selectId) {
      await selectAgent(selectId, false);
    } else {
      render();
    }
  } catch (err) {
    handleAuthError(err);
  }
}

async function selectAgent(id, rerenderFirst = true) {
  try {
    const agent = await api(`/api/admin/agents/${id}`);
    state.selectedId = id;
    const secrets = (agent.secret_keys || []).map((key) => ({
      key,
      value: "",
      stored: true,
      originalKey: key,
    }));
    state.draft = {
      id: agent.id,
      name: agent.name,
      description: agent.description,
      secrets: secrets.length ? secrets : [{ key: "", value: "", stored: false, originalKey: "" }],
    };
    state.logs = await api(`/api/admin/logs?agent_id=${encodeURIComponent(id)}`);
    state.error = "";
    render();
  } catch (err) {
    handleAuthError(err);
    if (rerenderFirst) {
      render();
    }
  }
}

function handleAuthError(err) {
  if (err.status === 401) {
    sessionStorage.removeItem(TOKEN_KEY);
    state.token = "";
    state.error = "Session expired. Log in again.";
    render();
    return;
  }
  state.error = err.message;
  state.notice = "";
  render();
}

function escapeHtml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function escapeAttr(value) {
  return escapeHtml(value).replaceAll("'", "&#39;");
}

async function boot() {
  if (state.token) {
    await loadAgents();
  } else {
    render();
  }
}

boot();
