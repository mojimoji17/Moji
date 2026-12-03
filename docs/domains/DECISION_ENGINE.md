# Domain Specification: Decision Engine

## Intent
تطبیق قصد خرید (Intent) و نیاز اعلام‌شده توسط خریدار با گزینه‌های موجود در کاتالوگ بر پایه ماتریس ارزش (Value Matrix).

## Input
- `Need`: شرح نیاز کاربری (مثلاً تجهیز کارگاه، ابزار کار، استفاده دانشجویی)
- `Budget`: سقف و بازه بودجه به تومان
- `Context`: شرایط استفاده، اولویت‌های غیرقابل‌مذاکره و زمان‌بندی
- `Priorities`: وزن‌دهی به باتری، سرعت، گارانتی یا زیبایی

## Value Scoring Formula
$$Value\ Score = w_q \cdot Quality + w_p \cdot PriceStability + w_w \cdot Warranty + w_t \cdot Trust + w_a \cdot Availability - w_d \cdot DeliveryTime$$

## Output Contract
ارائه ۳ راه‌حل مشخص (Best Match, Economic Alternative, Long-term Value).
