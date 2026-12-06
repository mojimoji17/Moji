use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::contract::OfferQuote;
use super::model::{CreateProductCommand, Product};
use crate::shared::pagination::Cursor;

/// Catalog-specific repository (no generic repository by design).
#[derive(Clone)]
pub struct CatalogRepository {
    pool: PgPool,
}

const OFFER_SELECT: &str = "SELECT o.id, o.product_id, o.seller_id, p.title AS product_title, o.price_tomans,
        o.version, o.price_updated_at, o.stock_verified_at, o.created_at
   FROM catalog.offers o JOIN catalog.products p ON p.id = o.product_id";

#[derive(Debug, sqlx::FromRow)]
pub struct OfferState {
    pub id: Uuid,
    pub price_tomans: i64,
}

/// Catalog-owned columns of an offer (stock lives in the Inventory context).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct OfferRow {
    pub id: Uuid,
    pub product_id: Uuid,
    pub seller_id: Uuid,
    pub product_title: String,
    pub price_tomans: i64,
    pub version: i64,
    pub price_updated_at: DateTime<Utc>,
    pub stock_verified_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

impl CatalogRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub async fn insert_product(&self, id: Uuid, cmd: &CreateProductCommand) -> Result<Product, sqlx::Error> {
        sqlx::query_as::<_, Product>(
            "INSERT INTO catalog.products (id, sku, title, category, attributes)
             VALUES ($1, $2, $3, $4, $5)
             RETURNING id, sku, title, category, attributes, created_at",
        )
        .bind(id)
        .bind(&cmd.sku)
        .bind(&cmd.title)
        .bind(&cmd.category)
        .bind(&cmd.attributes)
        .fetch_one(&self.pool)
        .await
    }

    pub async fn product_exists(&self, id: Uuid) -> Result<bool, sqlx::Error> {
        let (exists,): (bool,) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM catalog.products WHERE id = $1)")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
        Ok(exists)
    }

    /// Locks the existing offer row (if any) for the duration of the transaction.
    pub async fn lock_offer(
        conn: &mut PgConnection,
        product_id: Uuid,
        seller_id: Uuid,
    ) -> Result<Option<OfferState>, sqlx::Error> {
        sqlx::query_as::<_, OfferState>(
            "SELECT id, price_tomans FROM catalog.offers
              WHERE product_id = $1 AND seller_id = $2 FOR UPDATE",
        )
        .bind(product_id)
        .bind(seller_id)
        .fetch_optional(conn)
        .await
    }

    pub async fn insert_offer(
        conn: &mut PgConnection,
        id: Uuid,
        product_id: Uuid,
        seller_id: Uuid,
        price: i64,
        now: DateTime<Utc>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO catalog.offers (id, product_id, seller_id, price_tomans,
                                         price_updated_at, stock_verified_at, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $5, $5, $5)",
        )
        .bind(id)
        .bind(product_id)
        .bind(seller_id)
        .bind(price)
        .bind(now)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn update_offer(
        conn: &mut PgConnection,
        id: Uuid,
        price: i64,
        price_changed: bool,
        now: DateTime<Utc>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE catalog.offers
                SET price_tomans = $2, version = version + 1,
                    price_updated_at = CASE WHEN $3 THEN $4 ELSE price_updated_at END,
                    stock_verified_at = $4, updated_at = $4
              WHERE id = $1",
        )
        .bind(id)
        .bind(price)
        .bind(price_changed)
        .bind(now)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn record_price(conn: &mut PgConnection, offer_id: Uuid, price: i64, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO catalog.offer_price_history (offer_id, price_tomans, recorded_at) VALUES ($1, $2, $3)")
            .bind(offer_id)
            .bind(price)
            .bind(now)
            .execute(conn)
            .await?;
        Ok(())
    }

    pub async fn find_offer(&self, id: Uuid) -> Result<Option<OfferRow>, sqlx::Error> {
        sqlx::query_as::<_, OfferRow>(&format!("{OFFER_SELECT} WHERE o.id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
    }

    /// Keyset pagination on (created_at, id): O(limit) regardless of page depth.
    pub async fn list_offers(&self, after: Option<Cursor>, limit: i64) -> Result<Vec<OfferRow>, sqlx::Error> {
        match after {
            Some(c) => {
                sqlx::query_as::<_, OfferRow>(&format!(
                    "{OFFER_SELECT} WHERE (o.created_at, o.id) > ($1, $2) ORDER BY o.created_at, o.id LIMIT $3"
                ))
                .bind(c.created_at)
                .bind(c.id)
                .bind(limit)
                .fetch_all(&self.pool)
                .await
            }
            None => {
                sqlx::query_as::<_, OfferRow>(&format!("{OFFER_SELECT} ORDER BY o.created_at, o.id LIMIT $1"))
                    .bind(limit)
                    .fetch_all(&self.pool)
                    .await
            }
        }
    }

    pub async fn quotes(&self, offer_ids: &[Uuid]) -> Result<Vec<OfferQuote>, sqlx::Error> {
        let rows: Vec<(Uuid, Uuid, Uuid, String, i64, DateTime<Utc>)> = sqlx::query_as(
            "SELECT o.id, o.product_id, o.seller_id, p.title, o.price_tomans, o.price_updated_at
               FROM catalog.offers o JOIN catalog.products p ON p.id = o.product_id
              WHERE o.id = ANY($1)",
        )
        .bind(offer_ids)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(offer_id, product_id, seller_id, title, price, at)| OfferQuote {
                offer_id,
                product_id,
                seller_id,
                title,
                unit_price_tomans: price,
                available_quantity: 0, // filled from the Inventory contract by the service
                price_updated_at: at,
            })
            .collect())
    }
}
