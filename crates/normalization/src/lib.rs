use polars::prelude::*;
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatasetKind {
    TwapFills,
    PerpetualFills,
}

#[derive(Debug, Clone)]
pub struct SourceProvenance {
    pub source_file: String,
    pub source_revision: String,
}

/// Validate the observed source contract, standardize side/venue casing, and preserve
/// every input row with explicit quality flags. Read and write batches bound peak memory.
pub fn normalize_file(input: &Path, output: &Path, kind: DatasetKind) -> PolarsResult<()> {
    normalize_file_with_provenance(
        input,
        output,
        kind,
        &SourceProvenance {
            source_file: input
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            source_revision: "unresolved-local".into(),
        },
    )
}

pub fn normalize_file_with_provenance(
    input: &Path,
    output: &Path,
    kind: DatasetKind,
    provenance: &SourceProvenance,
) -> PolarsResult<()> {
    let input_path = input.to_string_lossy();
    let mut frame =
        LazyFrame::scan_parquet(input_path.as_ref().into(), ScanArgsParquet::default())?;
    let schema = frame.collect_schema()?;
    let required = [
        "coin",
        "dex",
        "address",
        "asset_class",
        "price",
        "size",
        "side",
        "timestamp",
        "trade_id",
        "twap_id",
        "crossed",
    ];
    let missing = required
        .iter()
        .filter(|name| !schema.contains(name))
        .copied()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(PolarsError::SchemaMismatch(
            format!(
                "{} missing required source columns: {}",
                input.display(),
                missing.join(", ")
            )
            .into(),
        ));
    }
    let timestamp = match schema.get("timestamp") {
        Some(DataType::Datetime(_, Some(timezone))) if timezone.as_str() == "UTC" => {
            col("timestamp")
        }
        Some(DataType::Datetime(_, Some(_))) => {
            col("timestamp").dt().convert_time_zone(TimeZone::UTC)
        }
        _ => {
            return Err(PolarsError::SchemaMismatch(
                "timestamp must be a timezone-aware datetime".into(),
            ));
        }
    };
    let maker_taker = if schema.contains("maker_taker") {
        col("maker_taker").cast(DataType::String)
    } else if schema.contains("is_maker") {
        when(col("is_maker").eq(lit(true)))
            .then(lit("maker"))
            .when(col("is_maker").eq(lit(false)))
            .then(lit("taker"))
            .otherwise(lit(NULL))
    } else {
        lit(NULL)
    };
    let optional_columns = ["fee", "fee_token", "order_id", "tx_hash"]
        .into_iter()
        .filter(|name| !schema.contains(name))
        .map(|name| lit(NULL).alias(name))
        .collect::<Vec<_>>();
    let output_path = output.to_path_buf();
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(|e| PolarsError::ComputeError(e.to_string().into()))?;
    }
    let temp_path = output_path.with_extension("parquet.part");
    if temp_path.exists() {
        fs::remove_file(&temp_path).map_err(|e| PolarsError::ComputeError(e.to_string().into()))?;
    }
    const BATCH: usize = 262_144;
    let mut offset = 0usize;
    let mut writer = None;
    loop {
        let file =
            File::open(input).map_err(|e| PolarsError::ComputeError(e.to_string().into()))?;
        let batch = ParquetReader::new(file)
            .with_slice(Some((offset, BATCH)))
            .finish()?;
        if batch.height() == 0 {
            break;
        }
        let height = batch.height();
        let normalized = batch
            .lazy()
            .with_columns(optional_columns.clone())
            .with_columns([
                col("side").str().to_lowercase().alias("side"),
                col("dex").str().to_lowercase().alias("dex"),
            ]);
        let normalized = normalized.with_columns([
            timestamp.clone().alias("timestamp_utc"),
            concat_str(
                [
                    col("dex"),
                    col("coin"),
                    col("address"),
                    col("trade_id").cast(DataType::String),
                ],
                "|",
                false,
            )
            .alias("fill_id"),
            (col("price") * col("size")).alias("executed_notional"),
            maker_taker.clone().alias("maker_taker"),
            lit(provenance.source_file.clone()).alias("source_file"),
            lit(provenance.source_revision.clone()).alias("source_revision"),
            (col("price")
                .is_not_null()
                .and(col("size").is_not_null())
                .and(col("price").gt(lit(0)))
                .and(col("size").gt(lit(0)))
                .and(col("coin").is_not_null())
                .and(col("dex").is_not_null())
                .and(col("address").is_not_null())
                .and(col("trade_id").is_not_null())
                .and(col("side").eq(lit("buy")).or(col("side").eq(lit("sell")))))
            .alias("is_valid_trade"),
        ]);
        let normalized = match kind {
            DatasetKind::TwapFills => {
                normalized.with_columns([lit(true).alias("is_canonical_trade")])
            }
            DatasetKind::PerpetualFills => normalized.with_columns([(col("crossed")
                .eq(lit(true))
                .and(col("side").eq(lit("buy")).or(col("side").eq(lit("sell")))))
            .alias("is_canonical_trade")]),
        };
        let mut processed = normalized
            .collect_with_engine(Engine::Streaming)?
            .unwrap_single();
        processed.rechunk_mut();
        if writer.is_none() {
            let file = File::create(&temp_path)
                .map_err(|e| PolarsError::ComputeError(e.to_string().into()))?;
            let schema = processed.schema().clone();
            writer = Some(ParquetWriter::new(file).batched(&schema)?);
        }
        writer
            .as_mut()
            .expect("writer created")
            .write_batch(&processed)?;
        offset += height;
        if height < BATCH {
            break;
        }
    }
    let Some(writer) = writer else {
        return Err(PolarsError::NoData(
            "input Parquet file contains no rows".into(),
        ));
    };
    writer.finish()?;
    fs::rename(&temp_path, &output_path)
        .map_err(|e| PolarsError::ComputeError(e.to_string().into()))?;
    Ok(())
}

pub fn parquet_files(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    if !root.exists() {
        return Ok(files);
    }
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path.is_dir() {
            files.extend(parquet_files(&path)?)
        } else if path.extension().is_some_and(|ext| ext == "parquet") {
            files.push(path)
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn fixture_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "execution-normalization-{}-{}.parquet",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn normalizes_sides_and_flags_invalid_and_noncanonical_market_rows() {
        let input = fixture_path();
        let output = fixture_path();
        let mut source = df!(
            "coin" => ["BTC", "BTC"],
            "dex" => ["Hyperliquid", "Hyperliquid"],
            "address" => ["0xabc", "0xabc"],
            "asset_class" => ["perp", "perp"],
            "price" => [100.0, -1.0],
            "size" => [2.0, 3.0],
            "side" => ["BUY", "Sell"],
            "timestamp" => [1_763_438_400_000i64, 1_763_438_401_000i64],
            "trade_id" => [10u64, 11u64],
            "twap_id" => [Some(7u64), Some(7u64)],
            "crossed" => [true, false]
        )
        .unwrap();
        source
            .replace(
                "timestamp",
                Series::new(
                    "timestamp".into(),
                    [1_763_438_400_000i64, 1_763_438_401_000i64],
                )
                .cast(&DataType::Datetime(
                    TimeUnit::Milliseconds,
                    Some(TimeZone::UTC),
                ))
                .unwrap()
                .into(),
            )
            .unwrap();
        ParquetWriter::new(File::create(&input).unwrap())
            .finish(&mut source)
            .unwrap();

        normalize_file(&input, &output, DatasetKind::PerpetualFills).unwrap();
        let result = ParquetReader::new(File::open(&output).unwrap())
            .finish()
            .unwrap();
        assert_eq!(result.height(), 2);
        assert_eq!(
            result.column("side").unwrap().str().unwrap().get(0),
            Some("buy")
        );
        assert_eq!(
            result.column("dex").unwrap().str().unwrap().get(0),
            Some("hyperliquid")
        );
        assert_eq!(
            result
                .column("is_valid_trade")
                .unwrap()
                .bool()
                .unwrap()
                .get(0),
            Some(true)
        );
        assert_eq!(
            result
                .column("is_valid_trade")
                .unwrap()
                .bool()
                .unwrap()
                .get(1),
            Some(false)
        );
        assert_eq!(
            result
                .column("is_canonical_trade")
                .unwrap()
                .bool()
                .unwrap()
                .get(0),
            Some(true)
        );
        assert_eq!(
            result
                .column("is_canonical_trade")
                .unwrap()
                .bool()
                .unwrap()
                .get(1),
            Some(false)
        );
        fs::remove_file(input).unwrap();
        fs::remove_file(output).unwrap();
    }
}
