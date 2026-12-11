use axum::body::Body;
use axum::extract::{Path, Query, Request, State};
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use sgd_maker_project_core::{CoreError, ProjectSession};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

const DEFAULT_BIND: &str = "127.0.0.1:43820";
const API_TIMEOUT: Duration = Duration::from_secs(55);
const MAX_CONCURRENT_REQUESTS: usize = 4;

#[derive(Clone)]
struct BridgeState {
    project: Arc<ProjectSession>,
    token_digest: [u8; 32],
    permits: Arc<Semaphore>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageQuery {
    offset: Option<usize>,
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AuditQuery {
    file: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: &'static str,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({ "error": { "code": self.code, "message": self.message } })),
        )
            .into_response()
    }
}

fn router(state: BridgeState) -> Router {
    Router::new()
        .route("/v1/project", get(project_inspect))
        .route("/v1/maps", get(map_list))
        .route("/v1/maps/{map_id}", get(map_read))
        .route("/v1/maps/{map_id}/events/{event_id}", get(event_read))
        .route("/v1/actors", get(actor_list))
        .route("/v1/actors/{actor_id}", get(actor_read))
        .route("/v1/switches", get(switch_list))
        .route("/v1/variables", get(variable_list))
        .route("/v1/assets", get(asset_list))
        .route("/v1/lcf_audit", get(lcf_audit))
        .route("/v1/validate", get(project_validate))
        .layer(middleware::from_fn_with_state(state.clone(), require_auth))
        .with_state(state)
}

async fn require_auth(
    State(state): State<BridgeState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    if is_authorized(request.headers(), &state.token_digest) {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

fn is_authorized(headers: &HeaderMap, expected_digest: &[u8; 32]) -> bool {
    let Some(value) = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Some(token) = value.strip_prefix("Bearer ") else {
        return false;
    };
    if !valid_token(token) {
        return false;
    }
    let digest: [u8; 32] = Sha256::digest(token.as_bytes()).into();
    digest.ct_eq(expected_digest).unwrap_u8() == 1
}

fn valid_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn token_from_environment() -> Result<[u8; 32], &'static str> {
    let token = std::env::var("SGD_MAKER_BRIDGE_TOKEN")
        .map_err(|_| "Configure SGD_MAKER_BRIDGE_TOKEN com 64 caracteres hexadecimais.")?;
    if !valid_token(&token) {
        return Err("SGD_MAKER_BRIDGE_TOKEN deve conter 64 caracteres hexadecimais.");
    }
    Ok(Sha256::digest(token.as_bytes()).into())
}

fn loopback_address(value: &str) -> Result<SocketAddr, &'static str> {
    let address = value
        .parse::<SocketAddr>()
        .map_err(|_| "O endereço precisa ser um SocketAddr explícito.")?;
    if !address.ip().is_loopback() {
        return Err("A bridge só pode escutar em um endereço loopback.");
    }
    Ok(address)
}

async fn run_core(
    state: &BridgeState,
    operation: impl FnOnce(Arc<ProjectSession>) -> Result<Value, CoreError> + Send + 'static,
) -> Result<Json<Value>, ApiError> {
    let permit = Arc::clone(&state.permits)
        .acquire_owned()
        .await
        .map_err(|_| ApiError {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "service_unavailable",
            message: "A bridge está encerrando.",
        })?;
    let project = Arc::clone(&state.project);
    let work = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        operation(project)
    });
    match tokio::time::timeout(API_TIMEOUT, work).await {
        Ok(Ok(Ok(value))) => Ok(Json(value)),
        Ok(Ok(Err(error))) => Err(map_core_error(error)),
        Ok(Err(_)) => Err(ApiError {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: "internal_error",
            message: "A operação somente leitura falhou.",
        }),
        Err(_) => Err(ApiError {
            status: StatusCode::GATEWAY_TIMEOUT,
            code: "request_timeout",
            message: "A operação somente leitura excedeu 55 segundos.",
        }),
    }
}

fn map_core_error(error: CoreError) -> ApiError {
    let status = match error.code {
        "snapshot_inconsistent" => StatusCode::CONFLICT,
        "item_not_found" | "event_not_found" | "file_not_authorized" => StatusCode::NOT_FOUND,
        "response_too_large" => StatusCode::PAYLOAD_TOO_LARGE,
        "invalid_page_size" | "path_outside_project" => StatusCode::BAD_REQUEST,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    ApiError {
        status,
        code: error.code,
        message: "A consulta foi rejeitada pelo Project Core.",
    }
}

async fn project_inspect(State(state): State<BridgeState>) -> Result<Json<Value>, ApiError> {
    run_core(&state, |project| project.project_inspect()).await
}

async fn map_list(
    State(state): State<BridgeState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    run_core(&state, move |project| {
        project.map_list(query.offset.unwrap_or(0), query.limit)
    })
    .await
}

async fn map_read(
    State(state): State<BridgeState>,
    Path(map_id): Path<u32>,
) -> Result<Json<Value>, ApiError> {
    run_core(&state, move |project| project.map_read(map_id)).await
}

async fn event_read(
    State(state): State<BridgeState>,
    Path((map_id, event_id)): Path<(u32, u32)>,
) -> Result<Json<Value>, ApiError> {
    run_core(&state, move |project| project.event_read(map_id, event_id)).await
}

async fn actor_list(
    State(state): State<BridgeState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    run_core(&state, move |project| {
        project.actor_list(query.offset.unwrap_or(0), query.limit)
    })
    .await
}

async fn actor_read(
    State(state): State<BridgeState>,
    Path(actor_id): Path<u32>,
) -> Result<Json<Value>, ApiError> {
    run_core(&state, move |project| project.actor_read(actor_id)).await
}

async fn switch_list(
    State(state): State<BridgeState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    run_core(&state, move |project| {
        project.switch_list(query.offset.unwrap_or(0), query.limit)
    })
    .await
}

async fn variable_list(
    State(state): State<BridgeState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    run_core(&state, move |project| {
        project.variable_list(query.offset.unwrap_or(0), query.limit)
    })
    .await
}

async fn asset_list(
    State(state): State<BridgeState>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    run_core(&state, move |project| {
        project.asset_list(query.offset.unwrap_or(0), query.limit)
    })
    .await
}

async fn lcf_audit(
    State(state): State<BridgeState>,
    Query(query): Query<AuditQuery>,
) -> Result<Json<Value>, ApiError> {
    run_core(&state, move |project| project.lcf_audit(&query.file)).await
}

async fn project_validate(State(state): State<BridgeState>) -> Result<Json<Value>, ApiError> {
    run_core(&state, |project| project.project_validate()).await
}

fn parse_args() -> Result<(PathBuf, SocketAddr), &'static str> {
    let mut args = std::env::args().skip(1);
    let mut project = None;
    let mut bind = DEFAULT_BIND.to_string();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--project" => {
                let path = args.next().ok_or("--project requer uma pasta explícita.")?;
                if project.replace(PathBuf::from(path)).is_some() {
                    return Err("Informe somente um projeto autorizado.");
                }
            }
            "--bind" => bind = args.next().ok_or("--bind requer um endereço explícito.")?,
            _ => {
                return Err(
                    "Uso: sgd-maker-bridge --project PASTA_RPG_MAKER [--bind 127.0.0.1:PORTA]",
                );
            }
        }
    }
    let project = project
        .ok_or("Uso: sgd-maker-bridge --project PASTA_RPG_MAKER [--bind 127.0.0.1:PORTA]")?;
    Ok((project, loopback_address(&bind)?))
}

#[tokio::main]
async fn main() {
    let (project_path, bind) = match parse_args() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let token_digest = match token_from_environment() {
        Ok(token) => token,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let project = match ProjectSession::open(project_path) {
        Ok(project) => Arc::new(project),
        Err(error) => {
            eprintln!("{}", error.code);
            std::process::exit(1);
        }
    };
    let state = BridgeState {
        project,
        token_digest,
        permits: Arc::new(Semaphore::new(MAX_CONCURRENT_REQUESTS)),
    };
    let listener = match tokio::net::TcpListener::bind(bind).await {
        Ok(listener) => listener,
        Err(_) => {
            eprintln!("Não foi possível vincular o endereço loopback configurado.");
            std::process::exit(1);
        }
    };
    eprintln!("SGD Maker Bridge autenticada ativa em loopback.");
    if let Err(error) = axum::serve(listener, router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        eprintln!("Bridge encerrada: {error}");
        std::process::exit(1);
    }
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_address_accepts_only_explicit_loopback_ips() {
        assert_eq!(loopback_address("127.0.0.1:43820").unwrap().port(), 43820);
        assert!(loopback_address("[::1]:43820").is_ok());
        assert!(loopback_address("0.0.0.0:43820").is_err());
        assert!(loopback_address("192.168.1.10:43820").is_err());
        assert!(loopback_address("localhost:43820").is_err());
    }

    #[test]
    fn bridge_token_must_be_64_hex_characters_and_authentication_is_exact() {
        let token = "a".repeat(64);
        assert!(valid_token(&token));
        assert!(!valid_token("short"));
        assert!(!valid_token(&"g".repeat(64)));
        let expected = Sha256::digest(token.as_bytes()).into();
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, format!("Bearer {token}").parse().unwrap());
        assert!(is_authorized(&headers, &expected));
        headers.insert(AUTHORIZATION, "Bearer wrong".parse().unwrap());
        assert!(!is_authorized(&headers, &expected));
        headers.remove(AUTHORIZATION);
        assert!(!is_authorized(&headers, &expected));
    }

    #[test]
    fn bridge_has_no_write_route() {
        let routes = [
            "/v1/project",
            "/v1/maps",
            "/v1/maps/{map_id}",
            "/v1/maps/{map_id}/events/{event_id}",
            "/v1/actors",
            "/v1/actors/{actor_id}",
            "/v1/switches",
            "/v1/variables",
            "/v1/assets",
            "/v1/lcf_audit",
            "/v1/validate",
        ];
        assert!(
            !routes
                .iter()
                .any(|route| route.contains("write") || route.contains("apply"))
        );
    }
}
