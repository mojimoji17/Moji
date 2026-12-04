# نقشه راه مهندسی و اجرای تولیدی (Production Execution Roadmap)
## Commerce OS Iran — Commerce Intelligence Platform

این سند برنامه پیاده‌سازی گام‌به‌گام و استاندارد مهندسی سیستم را بدون پیچیدگی‌های تصادفی (Accidental Complexity) و بدون اتکا به MVPهای ضعیف یا دورریختنی تعریف می‌کند.

---

### ۱. چرخه توسعه ۵ مرحله‌ای (5-Phase Production Strategy)

```
[Phase 1: Decision Commerce] -> [Phase 2: Project Commerce] -> [Phase 3: Seller Network] -> [Phase 4: Marketplace] -> [Phase 5: National Infrastructure]
```

- **Phase 1: Decision Commerce (هم‌اکنون در حال پیاده‌سازی)**
  - هدف: ورود از طریق موتور تصمیم‌گیری، بودجه و اعتماد.
  - تمرکز: حذف سرچ‌بار سنتی و ارائه بسته راه‌حل (Solution Bundle) به جای کالای خام.
  - هسته‌ها: Decision Engine, Trust Engine, Budget Engine.
  - استک: Rust/Axum + Next.js 14 + PostgreSQL (pgvector) + Redis + NATS.

- **Phase 2: Project Commerce (بسته‌های هوشمند چندمرحله‌ای)**
  - هدف: پوشش پروژه‌های خرید زندگی (جهیزیه کامل، بازسازی مغازه، راه‌اندازی استارتاپ).
  - خرید قسطی هوشمند بدون وابستگی انحصاری به یک شرکت لندتک.
  - سیستم هشدار افزایش قیمت بر مبنای تحلیل نوسان تاریخی.

- **Phase 3: Seller Network (شبکه فروشندگان اجتماعی و خرد)**
  - هدف: اتصال شبکه گسترده فروشندگان اینستاگرام، تلگرام و بازار سنتی.
  - موتور استخراج داده و موجودی از کانال‌ها و پیام‌رسان‌ها (Normalizer Pipeline).

- **Phase 4: Marketplace با استانداردهای سخت‌گیرانه کیفیت**
  - باز کردن تدریجی بازارگاه فقط برای فروشندگانی که حداقل ۳ ماه در Tier A یا B حضور داشته‌اند.

- **Phase 5: Commerce Infrastructure**
  - تبدیل پلتفرم به زیرساخت ابری تجارت الکترونیک ایران (APIها و سرویس‌های تصمیم‌گیری به عنوان سرویس برای سایر استارتاپ‌ها).

---

### ۲. حذف پیچیدگی‌های تصادفی (Eliminating Accidental Complexity)
- **نه به مایکروسرویس زودهنگام**: سیستم به صورت یک **Modular Monolith** یکپارچه پیاده شده و تفکیک دامنه‌ها فقط با مرزهای دقیق کد، رویداد و پایگاه داده منطقی تضمین می‌شود.
- **نه به دیتابیس اشتراکی**: هیچ ماژولی اجازه کوئری زدن مستقیم به جداول دامنه دیگر را ندارد.
- **تضمین تحویل رویدادها با Outbox Pattern**: تمامی رخدادهای کلیدی همزمان با تراکنش اصلی ذخیره شده و پس از ثبت، به NATS فرستاده می‌شوند.

---

### ۳. وضعیت اجرا (به‌روزرسانی v3.6.0 — ۱۴ آذر ۱۴۰۵)

| لایه | وضعیت |
|---|---|
| Catalog (محصول، پیشنهاد فروشنده، تاریخچه قیمت) | **پایدار روی PostgreSQL** + رویداد تغییر قیمت/موجودی |
| Ordering (سفارش با قفل قیمت) | **پایدار روی PostgreSQL**، قیمت از کاتالوگ، Idempotency در دیتابیس |
| Outbox → NATS JetStream | **فعال**؛ رله با SKIP LOCKED، de-dup، backoff و Dead Letter |
| Decision / Trust / Budget / Bundle / Knowledge / AI | محاسباتی بدون حالت؛ هنوز روی داده نمونه |
| Projects / Seller Ingestion / Payment & Escrow | هنوز in-memory؛ به‌ترتیب مهاجرت می‌کنند (Strangler) |

گام‌های بعدی به ترتیب وابستگی:
1. **Identity** (OIDC/Passkey، نقش‌های خریدار/فروشنده/ادمین) — پیش‌نیاز هر استقرار عمومی؛ endpointهای نوشتن کاتالوگ پشت آن قرار می‌گیرند.
2. **Inventory Reservation** — رزرو موجودی هنگام قفل قیمت و آزادسازی خودکار با انقضای قفل (مصرف رویداد `order_placed`).
3. **Seller Ingestion → Catalog** — خروجی Normalizer مستقیم به `PUT offers` و تغذیه Trust Engine از رویدادهای قیمت.
4. **Payment & Escrow روی PostgreSQL** با درگاه واقعی شاپرک.
