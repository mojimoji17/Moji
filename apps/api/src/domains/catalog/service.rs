use async_trait::async_trait;
use chrono::Utc;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

use super::contract::{OfferQuote, PriceBook};
use super::model::{CreateProductCommand, Offer, OfferPriceChangedV1, OfferStockChangedV1, Product, UpsertOfferCommand};
use super::repository::{CatalogRepository, OfferRow};
use crate::domains::inventory::contract::{StockLedger, StockLevel};
use crate::domains::identity::model::{Principal, Role};
use crate::domains::identity::policy;
use crate::error::AppError;
use crate::shared::outbox::{self, NewOutboxEvent};
use crate::shared::pagination::{Cursor, Page, PageQuery};

pub const MAX_PRICE_TOMANS: i64 = 100_000_000_000; // 100B toman sanity ceiling
pub const MAX_STOCK: i32 = 1_000_000;

#[derive(Clone)]
pub struct CatalogService {
    repo: CatalogRepository,
    stock: Arc<dyn StockLedger>,
}

fn merge(row: OfferRow, level: Option<&StockLevel>) -> Offer {
    let (on_hand, reserved, available) = level.map(|l| (l.on_hand, l.reserved, l.available)).unwrap_or((0, 0, 0));
    Offer {
        id: row.id,
        product_id: row.product_id,
        seller_id: row.seller_id,
        product_title: row.product_title,
        price_tomans: row.price_tomans,
        stock_quantity: on_hand,
        reserved_quantity: reserved,
        available_quantity: available,
        version: row.version,
        price_updated_at: row.price_updated_at,
        stock_verified_at: row.stock_verified_at,
        created_at: row.created_at,
    }
}

impl CatalogService {
    pub fn new(repo: CatalogRepository, stock: Arc<dyn StockLedger>) -> Self {
        Self { repo, stock }
    }

    async fn with_stock(&self, rows: Vec<OfferRow>) -> Result<Vec<Offer>, AppError> {
        let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
        let levels: HashMap<Uuid, StockLevel> = self.stock.levels(&ids).await?.into_iter().map(|l| (l.offer_id, l)).collect();
        Ok(rows.into_iter().map(|r| { let l = levels.get(&r.id); merge(r, l) }).collect())
    }

    async fn find_offer(&self, id: Uuid) -> Result<Option<Offer>, AppError> {
        match self.repo.find_offer(id).await? {
            Some(row) => Ok(self.with_stock(vec![row]).await?.pop()),
            None => Ok(None),
        }
    }

    /// Catalog curation: admins and sellers may add products.
    pub async fn create_product(&self, actor: &Principal, cmd: CreateProductCommand) -> Result<Product, AppError> {
        policy::require_any_role(actor, &[Role::Admin, Role::Seller])?;
        let sku = cmd.sku.trim();
        if sku.is_empty() || sku.len() > 64 {
            return Err(AppError::BadRequest("SKU باید ۱ تا ۶۴ کاراکتر باشد".into()));
        }
        if cmd.title.trim().chars().count() < 2 || cmd.category.trim().chars().count() < 2 {
            return Err(AppError::BadRequest("عنوان و دسته‌بندی محصول الزامی است".into()));
        }
        let cmd = CreateProductCommand {
            sku: sku.to_string(),
            title: cmd.title.trim().to_string(),
            category: cmd.category.trim().to_string(),
            attributes: if cmd.attributes.is_null() { serde_json::json!({}) } else { cmd.attributes },
        };
        match self.repo.insert_product(Uuid::new_v4(), &cmd).await {
            Ok(p) => Ok(p),
            Err(sqlx::Error::Database(db)) if db.is_unique_violation() => {
                Err(AppError::Conflict(format!("محصولی با SKU «{}» از قبل وجود دارد", cmd.sku)))
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Creates or updates a seller's offer. Price history and domain events are written atomically.
    /// A seller may change only its own offers (seller membership); admins may change any.
    pub async fn upsert_offer(&self, actor: &Principal, product_id: Uuid, seller_id: Uuid, cmd: UpsertOfferCommand) -> Result<Offer, AppError> {
        policy::require_seller_access(actor, seller_id)?;
        if cmd.price_tomans <= 0 || cmd.price_tomans > MAX_PRICE_TOMANS {
            return Err(AppError::BadRequest("قیمت باید عددی مثبت و معقول (به تومان) باشد".into()));
        }
        if !(0..=MAX_STOCK).contains(&cmd.stock_quantity) {
            return Err(AppError::BadRequest("موجودی باید بین ۰ و ۱٬۰۰۰٬۰۰۰ باشد".into()));
        }
        if !self.repo.product_exists(product_id).await? {
            return Err(AppError::NotFound("محصول یافت نشد".into()));
        }

        let now = Utc::now();
        let mut tx = self.repo.pool().begin().await?;
        let existing = CatalogRepository::lock_offer(&mut tx, product_id, seller_id).await?;

        let (offer_id, prev_price) = match existing {
            Some(state) => {
                let price_changed = state.price_tomans != cmd.price_tomans;
                CatalogRepository::update_offer(&mut tx, state.id, cmd.price_tomans, price_changed, now).await?;
                (state.id, Some(state.price_tomans))
            }
            None => {
                let id = Uuid::new_v4();
                CatalogRepository::insert_offer(&mut tx, id, product_id, seller_id, cmd.price_tomans, now).await?;
                (id, None)
            }
        };
        // Stock is owned by Inventory; the seller's declaration commits atomically with the offer change.
        let declared = self.stock.declare_on_hand(&mut tx, offer_id, cmd.stock_quantity, now).await?;
        let prev_stock = declared.previous_on_hand;

        if prev_price != Some(cmd.price_tomans) {
            CatalogRepository::record_price(&mut tx, offer_id, cmd.price_tomans, now).await?;
            let change_pct = prev_price.map(|p| ((cmd.price_tomans - p) as f64 / p as f64 * 10_000.0).round() / 100.0);
            let payload = OfferPriceChangedV1 {
                offer_id,
                product_id,
                seller_id,
                previous_price_tomans: prev_price,
                new_price_tomans: cmd.price_tomans,
                change_pct,
                changed_at: now,
            };
            let event = NewOutboxEvent::new("catalog", offer_id, "offer_price_changed", 1, serde_json::to_value(payload).map_err(|_| AppError::Internal)?);
            outbox::enqueue(&mut tx, &event).await?;
        }
        if prev_stock != Some(cmd.stock_quantity) {
            let payload = OfferStockChangedV1 { offer_id, previous_quantity: prev_stock, new_quantity: cmd.stock_quantity, verified_at: now };
            let event = NewOutboxEvent::new("catalog", offer_id, "offer_stock_changed", 1, serde_json::to_value(payload).map_err(|_| AppError::Internal)?);
            outbox::enqueue(&mut tx, &event).await?;
        }

        tx.commit().await?;
        self.find_offer(offer_id).await?.ok_or(AppError::Internal)
    }

    pub async fn get_offer(&self, id: Uuid) -> Result<Offer, AppError> {
        self.find_offer(id).await?.ok_or_else(|| AppError::NotFound("پیشنهاد فروش یافت نشد".into()))
    }

    pub async fn list_offers(&self, q: PageQuery) -> Result<Page<Offer>, AppError> {
        let limit = q.limit();
        let mut rows = self.repo.list_offers(q.cursor()?, limit + 1).await?;
        let next_cursor = if rows.len() as i64 > limit {
            rows.truncate(limit as usize);
            rows.last().map(|o| Cursor { created_at: o.created_at, id: o.id }.encode())
        } else {
            None
        };
        Ok(Page { items: self.with_stock(rows).await?, next_cursor })
    }
}

#[async_trait]
impl PriceBook for CatalogService {
    async fn quote(&self, offer_ids: &[Uuid]) -> Result<Vec<OfferQuote>, AppError> {
        let mut quotes = self.repo.quotes(offer_ids).await?;
        let levels: HashMap<Uuid, i32> = self.stock.levels(offer_ids).await?.into_iter().map(|l| (l.offer_id, l.available)).collect();
        for q in &mut quotes {
            q.available_quantity = levels.get(&q.offer_id).copied().unwrap_or(0);
        }
        Ok(quotes)
    }
}
