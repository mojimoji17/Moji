use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use std::sync::Arc;
use uuid::Uuid;

use super::model::{CreateProductCommand, Offer, Product, UpsertOfferCommand};
use super::service::CatalogService;
use crate::domains::identity::auth::AuthUser;
use crate::error::AppResult;
use crate::shared::pagination::{Page, PageQuery};

pub async fn create_product(
    State(svc): State<Arc<CatalogService>>,
    AuthUser(actor): AuthUser,
    Json(cmd): Json<CreateProductCommand>,
) -> AppResult<(StatusCode, Json<Product>)> {
    Ok((StatusCode::CREATED, Json(svc.create_product(&actor, cmd).await?)))
}

/// PUT is naturally idempotent: the same body converges to the same state and emits no duplicate events.
pub async fn upsert_offer(
    State(svc): State<Arc<CatalogService>>,
    AuthUser(actor): AuthUser,
    Path((product_id, seller_id)): Path<(Uuid, Uuid)>,
    Json(cmd): Json<UpsertOfferCommand>,
) -> AppResult<Json<Offer>> {
    Ok(Json(svc.upsert_offer(&actor, product_id, seller_id, cmd).await?))
}

pub async fn get_offer(State(svc): State<Arc<CatalogService>>, Path(id): Path<Uuid>) -> AppResult<Json<Offer>> {
    Ok(Json(svc.get_offer(id).await?))
}

pub async fn list_offers(State(svc): State<Arc<CatalogService>>, Query(q): Query<PageQuery>) -> AppResult<Json<Page<Offer>>> {
    Ok(Json(svc.list_offers(q).await?))
}
