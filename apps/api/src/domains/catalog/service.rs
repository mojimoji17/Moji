use async_trait::async_trait;
use chrono::Utc;
use uuid::Uuid;

use super::contract::{OfferQuote, PriceBook};
use super::model::{CreateProductCommand, Offer, OfferPriceChangedV1, OfferStockChangedV1, Product, UpsertOfferCommand};
use super::repository::CatalogRepository;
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
}

impl CatalogService {
    pub fn new(repo: CatalogRepository) -> Self {
        Self { repo }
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

        let (offer_id, prev_price, prev_stock) = match existing {
            Some(state) => {
                let price_changed = state.price_tomans != cmd.price_tomans;
                CatalogRepository::update_offer(&mut tx, state.id, cmd.price_tomans, cmd.stock_quantity, price_changed, now).await?;
                (state.id, Some(state.price_tomans), Some(state.stock_quantity))
            }
            None => {
                let id = Uuid::new_v4();
                CatalogRepository::insert_offer(&mut tx, id, product_id, seller_id, cmd.price_tomans, cmd.stock_quantity, now).await?;
                (id, None, None)
            }
        };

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
        self.repo.find_offer(offer_id).await?.ok_or(AppError::Internal)
    }

    pub async fn get_offer(&self, id: Uuid) -> Result<Offer, AppError> {
        self.repo.find_offer(id).await?.ok_or_else(|| AppError::NotFound("پیشنهاد فروش یافت نشد".into()))
    }

    pub async fn list_offers(&self, q: PageQuery) -> Result<Page<Offer>, AppError> {
        let limit = q.limit();
        let mut items = self.repo.list_offers(q.cursor()?, limit + 1).await?;
        let next_cursor = if items.len() as i64 > limit {
            items.truncate(limit as usize);
            items.last().map(|o| Cursor { created_at: o.created_at, id: o.id }.encode())
        } else {
            None
        };
        Ok(Page { items, next_cursor })
    }
}

#[async_trait]
impl PriceBook for CatalogService {
    async fn quote(&self, offer_ids: &[Uuid]) -> Result<Vec<OfferQuote>, AppError> {
        Ok(self.repo.quotes(offer_ids).await?)
    }
}
