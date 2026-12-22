# MCP integration

This document matches the running `agent-supports` MCP server in `/home/weixian/code/agent-supports/backend/src/mcp.rs`.

Each agent manages only its own secrets. MCP cannot list agents or read another agent's data.

## Endpoint

- Default URL: `http://127.0.0.1:8787/mcp`
- Transport: HTTP `POST` with a JSON-RPC 2.0 body
- `GET /mcp` returns `405` with `{"error":"use POST /mcp with JSON-RPC"}`
- Bind address comes from `AGENT_SUPPORTS_BIND` (default `127.0.0.1:8787`)
- Local runs listen on localhost unless that variable is changed
- Docker Compose sets `AGENT_SUPPORTS_BIND=0.0.0.0:8787` inside the container and publishes `127.0.0.1:8787` on the host

JSON batches are accepted: a JSON array of requests returns a JSON array of responses.

Requests with no `id` (notifications such as `notifications/initialized`) return HTTP `202` and an empty body.

If `Accept` contains `text/event-stream` and does not contain `application/json`, the JSON-RPC payload is wrapped as one SSE `message` event. Otherwise the response is `application/json`.

## Auth

Every `POST /mcp` call requires the calling agent's own token:

```http
Authorization: Bearer <agent-token>
```

Copy the token from the admin UI for that agent. The `Bearer` scheme is matched case-insensitively. Missing or wrong tokens return HTTP `401` with `{"error":"unauthorized"}`.

The admin UI session token is not valid for MCP. A shared environment token is not used.

## Environment variable names

The backend needs these names. Do not put real values in this file or in client config committed to git.

Required to start the server:

- `AGENT_SUPPORTS_ENCRYPTION_KEY` — 32-byte AES-256-GCM key as 64 hex characters or base64
- `AGENT_SUPPORTS_ADMIN_PASSWORD` — admin UI password

Optional:

- `AGENT_SUPPORTS_BIND` — default `127.0.0.1:8787`
- `AGENT_SUPPORTS_DB_PATH` — default `./data/agent-supports.db`
- `AGENT_SUPPORTS_CORS_ORIGINS` — default `http://127.0.0.1:5173,http://localhost:5173`
- `AGENT_SUPPORTS_SESSION_TTL_SECS` — admin session lifetime, default `28800`
- `AGENT_SUPPORTS_LOGIN_MAX_FAILURES` — failed admin logins before lockout, default `5`
- `AGENT_SUPPORTS_LOGIN_LOCKOUT_SECS` — admin login lockout duration, default `900`

MCP clients need the URL and that agent's token from the admin UI.

## JSON-RPC methods

Send `"jsonrpc": "2.0"`. Supported methods:

| Method | Purpose |
| --- | --- |
| `initialize` | Handshake. Returns `protocolVersion` `2024-11-05`, tools capability, and server info `agent-supports` `0.1.0`. |
| `ping` | Returns `{}`. |
| `tools/list` | Lists the tools below. |
| `tools/call` | Runs one tool. Params: `{ "name": "<tool>", "arguments": { ... } }`. |
| `notifications/initialized` | Notification (no `id`). HTTP `202`. |

Unknown methods with an `id` return JSON-RPC error `-32601`. A missing or wrong `jsonrpc` value returns `-32600`. Invalid tool arguments return `-32602`.

Successful `tools/call` results look like:

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "result": {
    "content": [{ "type": "text", "text": "<pretty-printed JSON>" }],
    "isError": false
  }
}
```

A missing secret returns `isError: true` and text `not found`. Creating a key that already exists returns `secret already exists`.

## Tools

Tools never take an `agent_id`. The token selects the agent.

### `list_secrets`

No arguments.

Returns this agent's secret keys with `created_at` and `updated_at`. Values are omitted.

### `get_secret`

| Argument | Type | Required |
| --- | --- | --- |
| `key` | string | yes |

Decrypts and returns `{ "key", "value", "created_at", "updated_at" }` for this agent.

### `create_secret`

| Argument | Type | Required |
| --- | --- | --- |
| `key` | string | yes |
| `value` | string | yes |

Creates a new secret for this agent.

### `update_secret`

| Argument | Type | Required |
| --- | --- | --- |
| `key` | string | yes |
| `value` | string | yes |

Replaces an existing secret value and updates `updated_at`.

### `delete_secret`

| Argument | Type | Required |
| --- | --- | --- |
| `key` | string | yes |

Deletes one of this agent's secrets.

## Cursor / Claude MCP config

Use placeholders only. Replace the token with the agent token copied from the admin UI.

```json
{
  "mcpServers": {
    "agent-supports": {
      "url": "http://127.0.0.1:8787/mcp",
      "headers": {
        "Authorization": "Bearer change-me-agent-token"
      }
    }
  }
}
```

The client must `POST` JSON-RPC to that URL. This server does not offer stdio or a `GET` SSE session stream.

## curl example

```bash
# Handshake
curl -s http://127.0.0.1:8787/mcp \
  -H "Authorization: Bearer $AGENT_TOKEN" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"cli","version":"0.1.0"}}}'

# Create then read one secret for this agent
curl -s http://127.0.0.1:8787/mcp \
  -H "Authorization: Bearer $AGENT_TOKEN" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"create_secret","arguments":{"key":"api_key","value":"placeholder-secret"}}}'

curl -s http://127.0.0.1:8787/mcp \
  -H "Authorization: Bearer $AGENT_TOKEN" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json" \
  -d '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_secret","arguments":{"key":"api_key"}}}'
```

`$AGENT_TOKEN` is the token for one agent. Do not paste a real token into saved docs.
