use axum::{
    Json,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use serde_json::json;
use short_signed_id::{B32_LEN, ShortSignedId};
use std::{collections::BTreeMap, sync::LazyLock};

use crate::{API_KEY, DOMAIN, KEY};

// andy.io compatible email creation endpoint
#[derive(Deserialize)]
pub struct CreateEmailRequest {
    domain: Option<String>,
    #[allow(dead_code)]
    description: Option<String>,
}

#[derive(Serialize)]
pub struct CreateEmailResponse {
    data: EmailData,
}

#[derive(Serialize)]
pub struct EmailData {
    email: String,
}

pub enum CreateEmailError {
    Unauthenticated,
    Validation(&'static str, String),
    #[allow(dead_code)]
    TooManyRequests,
    Server,
}

impl IntoResponse for CreateEmailError {
    fn into_response(self) -> Response {
        match self {
            Self::Unauthenticated => (
                StatusCode::UNAUTHORIZED,
                Json(json!({ "message": "Unauthenticated." })),
            )
                .into_response(),
            Self::Validation(field, msg) => {
                let errors: BTreeMap<_, _> = [(field, vec![msg.clone()])].into();
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(json!({ "message": msg, "errors": errors })),
                )
                    .into_response()
            }
            Self::TooManyRequests => (
                StatusCode::TOO_MANY_REQUESTS,
                "You have reached your hourly limit for creating new aliases",
            )
                .into_response(),
            Self::Server => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "message": "Server Error" })),
            )
                .into_response(),
        }
    }
}

// local part length limit
const LOCAL_PART_LIMIT: usize = 64; // defined in RFC 5321, and outlook does allow this
// regex for names which are safe to use with most services
static NAME_REGEX: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(&format!(
        r"^[a-z](?:[a-z0-9._-]{{0,{}}}[a-z])?$",
        LOCAL_PART_LIMIT - 2 /* head and tail */ - 1 /* dot */ - B32_LEN
    ))
    .unwrap()
});

pub async fn create_email(
    headers: HeaderMap,
    Json(req): Json<CreateEmailRequest>,
) -> Result<(StatusCode, Json<CreateEmailResponse>), CreateEmailError> {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    if token != API_KEY.get().unwrap().as_deref() {
        return Err(CreateEmailError::Unauthenticated);
    }

    let Some(name) = req.domain.as_deref().map(str::trim) else {
        return Err(CreateEmailError::Validation(
            "domain",
            "The domain field is required.".into(),
        ));
    };

    if !NAME_REGEX.is_match(name) {
        return Err(CreateEmailError::Validation(
            "domain",
            format!(
                "The domain field must match the regex {}.",
                NAME_REGEX.as_str()
            ),
        ));
    }

    let new_id = ShortSignedId::new(name.to_string(), KEY.get().unwrap(), &mut OsRng)
        .map_err(|_| CreateEmailError::Server)?;
    let email = format!("{}@{}", new_id, DOMAIN.get().unwrap());
    let data = EmailData { email };
    Ok((StatusCode::CREATED, Json(CreateEmailResponse { data })))
}
