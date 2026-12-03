-- Seed Verified Iranian Sellers
INSERT INTO sellers (id, business_name, province, verified, verified_at, trust_tier, current_trust_score)
VALUES
    ('a0000000-0000-0000-0000-000000000001', 'بازرگانی امین کالا (پایتخت)', 'تهران', true, NOW(), 'Tier A', 96.8),
    ('a0000000-0000-0000-0000-000000000002', 'توزیع مستقیم نوین ابزار', 'اصفهان', true, NOW(), 'Tier A', 94.5),
    ('a0000000-0000-0000-0000-000000000003', 'پخش مرکزی دیجیتال بازار', 'فارس', true, NOW(), 'Tier B', 84.0)
ON CONFLICT (id) DO NOTHING;
