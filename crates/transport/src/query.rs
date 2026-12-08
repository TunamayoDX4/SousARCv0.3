//! JSON QUERY routing until Axum's MethodFilter supports RFC 10008.
use axum::{
  Json,
  extract::{Request, State},
  handler::Handler,
  http::{Method, StatusCode, header},
  response::IntoResponse,
  routing::{MethodRouter, any, get},
};

pub fn json_query<H, T, S>(handler: H) -> MethodRouter<S>
where
  H: Handler<T, S>,
  T: 'static,
  S: Clone + Send + Sync + 'static,
{
  dispatch(handler, "QUERY, OPTIONS")
}

/// GET (and HEAD) serve the simple search on the same URI.
pub fn get_and_json_query<G, U, H, T, S>(
  simple: G,
  detailed: H,
) -> MethodRouter<S>
where
  G: Handler<U, S>,
  H: Handler<T, S>,
  U: 'static,
  T: 'static,
  S: Clone + Send + Sync + 'static,
{
  get(simple)
    .merge(dispatch(detailed, "GET, HEAD, QUERY, OPTIONS"))
}

fn dispatch<H, T, S>(
  handler: H,
  allow: &'static str,
) -> MethodRouter<S>
where
  H: Handler<T, S>,
  T: 'static,
  S: Clone + Send + Sync + 'static,
{
  any(move |State(state): State<S>, req: Request| async move {
    if req.method() == Method::QUERY {
      return handler.call(req, state).await;
    }
    let headers = [
      (header::ALLOW.as_str(), allow),
      ("accept-query", "application/json"),
    ];
    if req.method() == Method::OPTIONS {
      (StatusCode::NO_CONTENT, headers).into_response()
    } else {
      (
        StatusCode::METHOD_NOT_ALLOWED,
        headers,
        Json(
          serde_json::json!({"error": "method_not_allowed"}),
        ),
      )
        .into_response()
    }
  })
}
