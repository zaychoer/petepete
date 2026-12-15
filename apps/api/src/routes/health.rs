use std::sync::Arc;

use axum::{extract::State, Json};
use serde::Serialize;
use worker::Env;

use crate::error::{ok_json, ApiEnvelope, ApiError};

#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub database: &'static str,
}

#[worker::send]
pub async fn get_health(
    State(env): State<Arc<Env>>,
) -> Result<Json<ApiEnvelope<HealthResponse>>, ApiError> {
    let db = env.d1("DB")?;
    let _: Option<serde_json::Value> = db.prepare("SELECT 1 AS ok").first(None).await?;
    Ok(ok_json(HealthResponse {
        status: "ok",
        database: "connected",
    }))
}
