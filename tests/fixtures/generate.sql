-- Synthetic, deterministic inputs for the pipeline integration tests.
COPY (
  SELECT coin, 'hyperliquid'::VARCHAR AS dex, 'perp'::VARCHAR AS asset_class,
    'USDC'::VARCHAR AS quote_symbol, '0xabc'::VARCHAR AS address,
    twap_id::UBIGINT AS twap_id, order_id::UBIGINT AS order_id,
    trade_id::UBIGINT AS trade_id, ('tx' || trade_id)::VARCHAR AS tx_hash,
    side, price::DECIMAL(20,10) AS price, size::DECIMAL(20,10) AS size,
    timestamp::TIMESTAMPTZ AS timestamp, fee::DECIMAL(20,10) AS fee,
    'USDC'::VARCHAR AS fee_token, false AS is_liquidation, true AS crossed
  FROM (VALUES
    ('BTC',7,1,1001,'buy',100,2,'2025-11-18 00:00:00+00',0.2),
    ('BTC',7,1,1001,'buy',100,2,'2025-11-18 00:00:00+00',0.2),
    ('BTC',7,2,1002,'buy',110,3,'2025-11-18 00:00:01+00',0.3),
    ('BTC',7,4,1003,'buy',0,1,'2025-11-18 00:00:03+00',0),
    ('ETH',8,3,1101,'sell',200,1,'2025-11-18 00:00:02+00',0.1)
  ) AS f(coin,twap_id,order_id,trade_id,side,price,size,timestamp,fee)
) TO '__FIXTURE_DIR__/twap_fills_2025-11.parquet' (FORMAT PARQUET, COMPRESSION ZSTD);

COPY (
  SELECT coin, 'hyperliquid'::VARCHAR AS dex, 'perp'::VARCHAR AS asset_class,
    'USDC'::VARCHAR AS quote_symbol, false AS is_liquidation,
    '0xdef'::VARCHAR AS address, NULL::UBIGINT AS twap_id,
    trade_id::UBIGINT AS trade_id, side, price::DECIMAL(20,10) AS price,
    size::DECIMAL(20,10) AS size, timestamp::TIMESTAMPTZ AS timestamp, crossed
  FROM (VALUES
    ('BTC',1001,'buy',100,2,'2025-11-18 00:00:00+00',true),
    ('BTC',2002,'sell',105,4,'2025-11-18 00:00:01+00',true),
    ('BTC',2003,'sell',120,1,'2025-11-18 00:00:01+00',true),
    ('BTC',3000,'buy',900,10,'2025-11-18 00:00:01+00',false),
    ('ETH',1101,'sell',200,1,'2025-11-18 00:00:02+00',true),
    ('ETH',2100,'buy',190,4,'2025-11-18 00:00:02+00',true),
    ('BTC',2004,'buy',112,2,'2025-11-18 00:02:00+00',true),
    ('ETH',2101,'buy',195,2,'2025-11-18 00:02:00+00',true)
  ) AS f(coin,trade_id,side,price,size,timestamp,crossed)
) TO '__FIXTURE_DIR__/fills_perp_hyperliquid_2025-11-18.parquet' (FORMAT PARQUET, COMPRESSION ZSTD);
