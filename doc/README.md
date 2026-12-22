# agent-supports

A local service that supports agents: store agent records and secrets, then let agents read them over REST or MCP. The admin UI is a separate frontend.

- Backend: Rust, SQLite, REST, MCP
- Frontend: Vite admin UI (login, then view and edit agents)
- Secrets: AES-256-GCM. The encryption key comes from the environment, never from the database
- Hosting: Docker Compose is the default way to run the project
- Docs: this folder (`doc/`), including [mcp.md](mcp.md)

## Prerequisites

- Docker and Docker Compose
- OpenSSL (optional, for generating a key)

Local development without Docker also needs Rust/Cargo and Node.js 20+.

## Configure secrets

Copy the example config and fill in real values. Do not commit `.env`.

```bash
cp .env.example .env
```

Set the encryption key (32 bytes, 64 hex characters):

```bash
openssl rand -hex 32
```

Put that value in `AGENT_SUPPORTS_ENCRYPTION_KEY`. Also set:

- `AGENT_SUPPORTS_ADMIN_PASSWORD` — password for the admin UI

Each agent gets its own token when it is created. Copy that token from the admin UI. The backend refuses to start if the encryption key or admin password is missing.

## Run with Docker

From the repository root, after `.env` is filled in:

```bash
docker compose up --build
```

Compose reads `.env` for secrets. Inside the backend container the process binds `0.0.0.0:8787`; Compose publishes it on localhost only:

- Admin UI: [http://127.0.0.1:5173](http://127.0.0.1:5173)
- API / MCP: `http://127.0.0.1:8787`

SQLite data lives in the `agent-supports-data` volume.

Stop with `docker compose down`. Add `-v` only if you also want to delete the database volume.

## Run locally without Docker

Load the env file, then start the two processes separately:

```bash
set -a
source .env
set +a
cd backend
cargo run
```

```bash
cd frontend
npm install
npm run dev
```

The API listens on `http://127.0.0.1:8787` by default. The Vite dev server proxies `/api` to the backend.

Useful endpoints:

- `POST /api/admin/login` — admin password, returns a session token. Failed attempts are rate-limited
- `GET/POST /api/admin/agents` — list or create agents (admin session)
- `GET/PUT/DELETE /api/admin/agents/{id}` — view, edit, or delete an agent. Admin detail returns secret key names only
- `GET /api/admin/agents/{id}/secrets/{key}` — decrypt one secret for admin copy; the UI does not display the value
- `GET /api/admin/agents/{id}/token` — decrypt one agent token for admin copy
- `GET /api/admin/logs?agent_id=` — agent operation logs
- `GET /api/v1/me` — the calling agent's own record
- `GET/POST /api/v1/secrets` — list or create the calling agent's secrets
- `GET/PUT/DELETE /api/v1/secrets/{key}` — read, update, or delete one of the calling agent's secrets
- `POST /mcp` — MCP JSON-RPC for the calling agent's own secrets

Admin calls use the admin session token. Sessions expire after `AGENT_SUPPORTS_SESSION_TTL_SECS` (default 8 hours). After `AGENT_SUPPORTS_LOGIN_MAX_FAILURES` failed logins (default 5), login is locked for `AGENT_SUPPORTS_LOGIN_LOCKOUT_SECS` (default 15 minutes). Agent REST and MCP calls use that agent's token. The `Authorization` scheme is `Bearer` and is matched case-insensitively.

## Point an MCP client at the server

See [mcp.md](mcp.md). Summary:

- URL: `http://127.0.0.1:8787/mcp`
- Header: `Authorization: Bearer <agent-token>`
- Transport: HTTP POST with JSON-RPC 2.0

## Tests

Backend tests live in `backend/tests/`, not in `backend/src/`:

```bash
cd backend
cargo test
```

Frontend tests live in `frontend/tests/`:

```bash
cd frontend
npm test
```

The backend tests cover encrypt/decrypt and assert that stored SQLite rows and database files do not contain plaintext secrets.

## Security notes

- Secret values are encrypted with AES-256-GCM before they are written to SQLite.
- The encryption key is read from `AGENT_SUPPORTS_ENCRYPTION_KEY` and is never stored in the database.
- Error responses use generic messages and do not include secret values.
- Admin session tokens are stored hashed in memory and expire. Repeated failed logins lock the login endpoint.
- Keep `.env` out of git. `.env.example` contains placeholders only.
