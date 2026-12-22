use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::auth::{AgentAuth, authorize_agent_header};
use crate::error::AppError;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/mcp", post(handle_mcp).get(mcp_get))
}

async fn mcp_get() -> impl IntoResponse {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(json!({ "error": "use POST /mcp with JSON-RPC" })),
    )
}

#[derive(Debug, Deserialize)]
struct RpcRequest {
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: Option<String>,
    params: Option<Value>,
}

async fn handle_mcp(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Response, AppError> {
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let agent = authorize_agent_header(&state, auth)?;

    if body.is_array() {
        let mut results = Vec::new();
        for item in body.as_array().unwrap() {
            if let Some(resp) = dispatch(&state, &agent, item)? {
                results.push(resp);
            }
        }
        return Ok(rpc_response(&headers, Value::Array(results)));
    }

    match dispatch(&state, &agent, &body)? {
        Some(resp) => Ok(rpc_response(&headers, resp)),
        None => Ok(StatusCode::ACCEPTED.into_response()),
    }
}

fn rpc_response(headers: &HeaderMap, payload: Value) -> Response {
    let accept = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if accept.contains("text/event-stream") && !accept.contains("application/json") {
        let data = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into());
        let body = format!("event: message\ndata: {data}\n\n");
        (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/event-stream")],
            body,
        )
            .into_response()
    } else {
        (StatusCode::OK, Json(payload)).into_response()
    }
}

fn dispatch(state: &AppState, agent: &AgentAuth, body: &Value) -> Result<Option<Value>, AppError> {
    let req: RpcRequest = serde_json::from_value(body.clone())
        .map_err(|_| AppError::BadRequest("invalid JSON-RPC request".into()))?;
    if req.jsonrpc.as_deref() != Some("2.0") {
        return Ok(Some(rpc_error(req.id, -32600, "invalid JSON-RPC version")));
    }
    let method = req.method.unwrap_or_default();
    if req.id.is_none() {
        return Ok(None);
    }
    let id = req.id;
    let result = match method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "agent-supports", "version": "0.1.0" }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(tools_list()),
        "tools/call" => tools_call(state, agent, req.params.unwrap_or(Value::Null)),
        _ => {
            return Ok(Some(rpc_error(id, -32601, "method not found")));
        }
    };
    match result {
        Ok(value) => Ok(Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": value
        }))),
        Err(AppError::NotFound) => Ok(Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "content": [{ "type": "text", "text": "not found" }],
                "isError": true
            }
        }))),
        Err(AppError::Conflict) => Ok(Some(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "content": [{ "type": "text", "text": "secret already exists" }],
                "isError": true
            }
        }))),
        Err(AppError::BadRequest(msg)) => Ok(Some(rpc_error(id, -32602, &msg))),
        Err(_) => Ok(Some(rpc_error(id, -32603, "internal error"))),
    }
}

fn tools_list() -> Value {
    json!({
        "tools": [
            {
                "name": "list_secrets",
                "description": "List this agent's secret keys and timestamps. Secret values are omitted.",
                "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
            },
            {
                "name": "get_secret",
                "description": "Decrypt and return one of this agent's secret values.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "key": { "type": "string" } },
                    "required": ["key"]
                }
            },
            {
                "name": "create_secret",
                "description": "Create a new secret for this agent.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "key": { "type": "string" },
                        "value": { "type": "string" }
                    },
                    "required": ["key", "value"]
                }
            },
            {
                "name": "update_secret",
                "description": "Replace one of this agent's existing secret values.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "key": { "type": "string" },
                        "value": { "type": "string" }
                    },
                    "required": ["key", "value"]
                }
            },
            {
                "name": "delete_secret",
                "description": "Delete one of this agent's secrets.",
                "inputSchema": {
                    "type": "object",
                    "properties": { "key": { "type": "string" } },
                    "required": ["key"]
                }
            }
        ]
    })
}

fn tools_call(state: &AppState, agent: &AgentAuth, params: Value) -> Result<Value, AppError> {
    let name = params
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::BadRequest("tool name is required".into()))?;
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    let text = match name {
        "list_secrets" => {
            serde_json::to_string_pretty(&state.db.list_secret_meta(&agent.agent_id)?)
                .map_err(|_| AppError::Internal)?
        }
        "get_secret" => {
            let key = required_arg(&args, "key")?;
            let secret = state.db.get_secret(&state.crypto, &agent.agent_id, key)?;
            state
                .db
                .append_log(Some(&agent.agent_id), "agent", "secret.read", key)?;
            serde_json::to_string_pretty(&secret).map_err(|_| AppError::Internal)?
        }
        "create_secret" => {
            let key = required_arg(&args, "key")?;
            let value = required_arg(&args, "value")?;
            let meta = state
                .db
                .create_secret(&state.crypto, &agent.agent_id, key, value)?;
            state
                .db
                .append_log(Some(&agent.agent_id), "agent", "secret.create", key)?;
            serde_json::to_string_pretty(&meta).map_err(|_| AppError::Internal)?
        }
        "update_secret" => {
            let key = required_arg(&args, "key")?;
            let value = required_arg(&args, "value")?;
            let meta = state
                .db
                .update_secret(&state.crypto, &agent.agent_id, key, value)?;
            state
                .db
                .append_log(Some(&agent.agent_id), "agent", "secret.update", key)?;
            serde_json::to_string_pretty(&meta).map_err(|_| AppError::Internal)?
        }
        "delete_secret" => {
            let key = required_arg(&args, "key")?;
            state.db.delete_secret(&agent.agent_id, key)?;
            state
                .db
                .append_log(Some(&agent.agent_id), "agent", "secret.delete", key)?;
            serde_json::to_string_pretty(&json!({ "deleted": key }))
                .map_err(|_| AppError::Internal)?
        }
        "list_agents" | "get_agent" => {
            return Ok(json!({
                "content": [{ "type": "text", "text": "unknown tool: listing agents is not available" }],
                "isError": true
            }));
        }
        _ => {
            return Ok(json!({
                "content": [{ "type": "text", "text": format!("unknown tool: {name}") }],
                "isError": true
            }));
        }
    };
    Ok(json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    }))
}

fn required_arg<'a>(args: &'a Value, name: &str) -> Result<&'a str, AppError> {
    args.get(name)
        .and_then(|v| v.as_str())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| AppError::BadRequest(format!("{name} is required")))
}

fn rpc_error(id: Option<Value>, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}
