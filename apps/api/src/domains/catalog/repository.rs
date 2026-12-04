use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::contract::OfferQuote;
use super::model::{CreateProductCommand, Offer, Product};
use crate::shared::pagination::Cursor;

/// Catalog-specific repository (no generic repository by design).
#[derive(Clone)]
pub struct CatalogRepository {
    pool: PgPool,
}

const OFFER_SELECT: &str = "SELECT o.id, o.product_id, o.seller_id, p.title AS product_title, o.price_tomans,
        o.stock_quantity, o.version, o.price_updated_at, o.stock_verified_at, o.created_at
   FROM catalog.offers o JOIN catalog.products p ON p.id = o.product_id";

#[derive(Debug, sqlx::FromRow)]
pub struct OfferState {
    pub id: Uuid,
    pub price_tomans: i64,
    pub stock_quantity: i32,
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
            "SELECT id, price_tomans, stock_quantity FROM catalog.offers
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
        stock: i32,
        now: DateTime<Utc>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO catalog.offers (id, product_id, seller_id, price_tomans, stock_quantity,
                                         price_updated_at, stock_verified_at, created_at, updated_at)
             VALUES ($1, $2, $3, $4, $5, $6, $6, $6, $6)",
        )
        .bind(id)
        .bind(product_id)
        .bind(seller_id)
        .bind(price)
        .bind(stock)
        .bind(now)
        .execute(conn)
        .await?;
        Ok(())
    }

    pub async fn update_offer(
        conn: &mut PgConnection,
        id: Uuid,
        price: i64,
        stock: i32,
        price_changed: bool,
        now: DateTime<Utc>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE catalog.offers
                SET price_tomans = $2, stock_quantity = $3, version = version + 1,
                    price_updated_at = CASE WHEN $4 THEN $5 ELSE price_updated_at END,
                    stock_verified_at = $5, updated_at = $5
              WHERE id = $1",
        )
        .bind(id)
        .bind(price)
        .bind(stock)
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

    pub async fn find_offer(&self, id: Uuid) -> Result<Option<Offer>, sqlx::Error> {
        sqlx::query_as::<_, Offer>(&format!("{OFFER_SELECT} WHERE o.id = $1"))
            .bind(id)
            .fetch_optional(&self.pool)
            .await
    }

    /// Keyset pagination on (created_at, id): O(limit) regardless of page depth.
    pub async fn list_offers(&self, after: Option<Cursor>, limit: i64) -> Result<Vec<Offer>, sqlx::Error> {
        match after {
            Some(c) => {
                sqlx::query_as::<_, Offer>(&format!(
                    "{OFFER_SELECT} WHERE (o.created_at, o.id) > ($1, $2) ORDER BY o.created_at, o.id LIMIT $3"
                ))
                .bind(c.created_at)
                .bind(c.id)
                .bind(limit)
                .fetch_all(&self.pool)
                .await
            }
            None => {
                sqlx::query_as::<_, Offer>(&format!("{OFFER_SELECT} ORDER BY o.created_at, o.id LIMIT $1"))
                    .bind(limit)
                    .fetch_all(&self.pool)
                    .await
            }
        }
    }

    pub async fn quotes(&self, offer_ids: &[Uuid]) -> Result<Vec<OfferQuote>, sqlx::Error> {
        let rows: Vec<(Uuid, Uuid, Uuid, String, i64, i32, DateTime<Utc>)> = sqlx::query_as(
            "SELECT o.id, o.product_id, o.seller_id, p.title, o.price_tomans, o.stock_quantity, o.price_updated_at
               FROM catalog.offers o JOIN catalog.products p ON p.id = o.product_id
              WHERE o.id = ANY($1)",
        )
        .bind(offer_ids)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(offer_id, product_id, seller_id, title, price, qty, at)| OfferQuote {
                offer_id,
                product_id,
                seller_id,
                title,
                unit_price_tomans: price,
                available_quantity: qty,
                price_updated_at: at,
            })
            .collect())
    }
}
