use chrono::Utc;
use clap::{Parser, Subcommand, ValueEnum};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
    time::Instant,
};

const REPO: &str = "Hydromancer/hyperliquid-reservoir";
const REVISION: &str = "6b40203b4363771c26d4b1ecfda7dca92263e3d4";
const TREE_API: &str = "https://huggingface.co/api/datasets/Hydromancer/hyperliquid-reservoir/tree";

#[derive(Parser)]
#[command(
    name = "execution-cli",
    about = "Acquire and process Hyperliquid Reservoir market data"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List source files and immutable dataset revision.
    Discover {
        #[arg(long, default_value = "twap_fills", value_enum)]
        dataset: Dataset,
    },
    /// Inspect source field names and observed types using the Hugging Face Parquet preview.
    Inspect {
        #[arg(long, default_value = "twap_fills", value_enum)]
        dataset: Dataset,
    },
    /// Normalize local Parquet partitions with schema checks and explicit quality flags.
    Normalize {
        #[arg(long, default_value = "twap_fills", value_enum)]
        dataset: Dataset,
        #[arg(long, default_value = "data")]
        data_dir: PathBuf,
    },
    /// Download selected monthly TWAP source files. Perpetual daily files are selected with --dataset fills-perp.
    Ingest {
        #[arg(long, value_enum)]
        dataset: Option<Dataset>,
        /// Use a bounded development selection. For market tape run again with --dataset fills-perp --venue hyperliquid.
        #[arg(long, value_enum)]
        profile: Option<IngestionProfile>,
        #[arg(long)]
        from: Option<String>,
        #[arg(long)]
        to: Option<String>,
        /// Limit daily perpetual partitions to one venue (required for fills-perp downloads).
        #[arg(long)]
        venue: Option<String>,
        #[arg(long, default_value = "data/raw")]
        output: PathBuf,
        #[arg(long, default_value_t = 3)]
        concurrency: usize,
        #[arg(long)]
        dry_run: bool,
        /// Required before a non-dry-run full-profile acquisition.
        #[arg(long)]
        yes: bool,
    },
    /// Import existing local Parquet files without changing their contents.
    Import {
        #[arg(long, value_enum)]
        dataset: Dataset,
        #[arg(long)]
        input: PathBuf,
        #[arg(long)]
        venue: Option<String>,
        #[arg(long, default_value = "data/raw")]
        output: PathBuf,
    },
    /// Reconstruct TWAP parent orders from local monthly Parquet partitions.
    Reconstruct {
        #[arg(long, default_value = "data")]
        data_dir: PathBuf,
    },
    /// Alias for reconstruct that explicitly names the materialization step.
    Materialize {
        #[arg(long, default_value = "data")]
        data_dir: PathBuf,
    },
    /// Validate raw Parquet files against manifest size, checksum, and metadata.
    Validate {
        #[arg(long, default_value = "data")]
        data_dir: PathBuf,
        #[arg(long, value_enum)]
        dataset: Option<Dataset>,
    },
    /// Show local file inventory and recent ingestion runs.
    Status {
        #[arg(long, default_value = "data")]
        data_dir: PathBuf,
    },
    /// Time reconstruction over local partitions.
    Benchmark {
        #[arg(long, default_value = "data")]
        data_dir: PathBuf,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Dataset {
    TwapFills,
    FillsPerp,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum IngestionProfile {
    Starter,
    Research,
    Full,
}

impl IngestionProfile {
    fn label(self) -> &'static str {
        match self {
            Self::Starter => "starter",
            Self::Research => "research",
            Self::Full => "full",
        }
    }
}
impl Dataset {
    fn folder(self) -> &'static str {
        match self {
            Self::TwapFills => "twap_fills",
            Self::FillsPerp => "fills_perp",
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
struct Entry {
    path: String,
    size: u64,
    #[serde(default)]
    lfs: Option<LfsInfo>,
    #[serde(rename = "type")]
    kind: String,
}
#[derive(Debug, Deserialize, Serialize, Clone)]
struct LfsInfo {
    oid: String,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    repository: String,
    revision: String,
    path: String,
    size: u64,
    sha256: String,
    retrieved_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct IngestionRun {
    run_id: String,
    event: String,
    dataset: String,
    profile: Option<String>,
    status: String,
    started_at: String,
    finished_at: Option<String>,
    files_selected: usize,
    bytes_selected: u64,
    bytes_transferred: u64,
    duration_ms: Option<u128>,
    throughput_bytes_per_second: Option<f64>,
    error: Option<String>,
}

struct FetchResult {
    bytes_downloaded: u64,
}

#[derive(Debug)]
struct FetchError {
    message: String,
    transient: bool,
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for FetchError {}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    match Cli::parse().command {
        Command::Discover { dataset } => {
            let files = list(dataset).await?;
            println!(
                "source={REPO}\nrevision={REVISION}\ndataset={}\nfiles={}\nbytes={}",
                dataset.folder(),
                files.len(),
                files.iter().map(|f| f.size).sum::<u64>()
            );
            for f in files {
                println!(
                    "{}\t{} bytes\t{}",
                    f.path,
                    f.size,
                    f.lfs.map(|x| x.oid).unwrap_or_default()
                );
            }
        }
        Command::Inspect { dataset } => inspect(dataset).await?,
        Command::Normalize { dataset, data_dir } => {
            let kind = match dataset {
                Dataset::TwapFills => execution_normalization::DatasetKind::TwapFills,
                Dataset::FillsPerp => execution_normalization::DatasetKind::PerpetualFills,
            };
            let source = data_dir.join("raw").join(dataset.folder());
            let target = data_dir.join("normalized").join(dataset.folder());
            let rejected_root = data_dir.join("rejected").join(dataset.folder());
            let raw_root = data_dir.join("raw");
            let manifests_root = data_dir.join("manifests");
            let files = execution_normalization::parquet_files(&source)?;
            if files.is_empty() {
                return Err(
                    format!("no local Parquet files found under {}", source.display()).into(),
                );
            }
            for file in files {
                let rel = file.strip_prefix(&source)?;
                let output = target.join(rel);
                let rejected = rejected_root.join(rel);
                let base_output = output.with_extension("normalization-base.parquet");
                let source_relative = file.strip_prefix(&raw_root)?;
                let manifest_path = manifests_root.join(format!(
                    "{}.json",
                    source_relative.to_string_lossy().replace('/', "_")
                ));
                let source_revision = if manifest_path.exists() {
                    let manifest: Manifest =
                        serde_json::from_slice(&std::fs::read(&manifest_path)?)?;
                    manifest.revision
                } else {
                    "unresolved-local".to_owned()
                };
                let provenance = execution_normalization::SourceProvenance {
                    source_file: source_relative.to_string_lossy().into_owned(),
                    source_revision,
                };
                execution_normalization::normalize_file_with_provenance(
                    &file,
                    &base_output,
                    kind,
                    &provenance,
                )?;
                execution_storage::finalize_normalized_file(&base_output, &output, &rejected)?;
                std::fs::remove_file(base_output)?;
                println!("normalized {}", file.display());
            }
        }
        Command::Reconstruct { data_dir } => {
            let count = execution_storage::reconstruct(&data_dir)?;
            println!(
                "materialized {count} parent orders to {}/processed/executions.parquet",
                data_dir.display()
            );
        }
        Command::Materialize { data_dir } => materialize(&data_dir)?,
        Command::Validate { data_dir, dataset } => validate_data(&data_dir, dataset)?,
        Command::Status { data_dir } => status(&data_dir)?,
        Command::Benchmark { data_dir } => benchmark(&data_dir)?,
        Command::Ingest {
            dataset,
            profile,
            from,
            to,
            venue,
            output,
            concurrency,
            dry_run,
            yes,
        } => {
            let dataset = dataset.unwrap_or(Dataset::TwapFills);
            let (from, to, venue) = match profile {
                Some(IngestionProfile::Starter) => {
                    let bounds = if matches!(dataset, Dataset::FillsPerp) {
                        ("2025-11-18".to_string(), "2025-11-18".to_string())
                    } else {
                        ("2025-11-18".to_string(), "2025-11-30".to_string())
                    };
                    (
                        from.or(Some(bounds.0)),
                        to.or(Some(bounds.1)),
                        venue.or_else(|| {
                            matches!(dataset, Dataset::FillsPerp).then(|| "hyperliquid".to_string())
                        }),
                    )
                }
                Some(IngestionProfile::Research) => {
                    if from.is_none() || to.is_none() {
                        return Err(
                            "research profile requires --from and --to dates in YYYY-MM-DD format"
                                .into(),
                        );
                    }
                    (from, to, venue)
                }
                Some(IngestionProfile::Full) => {
                    if from.is_some() || to.is_some() || venue.is_some() {
                        return Err(
                            "full profile selects all dates and venues; omit --from, --to, and --venue"
                                .into(),
                        );
                    }
                    if !dry_run && !yes {
                        return Err(
                            "full profile may acquire the entire dataset; review --dry-run and pass --yes to continue"
                                .into(),
                        );
                    }
                    (None, None, None)
                }
                None => (from, to, venue),
            };
            validate_date_range(&from, &to)?;
            if yes && !matches!(profile, Some(IngestionProfile::Full)) {
                return Err("--yes is only valid with --profile full".into());
            }
            if profile.is_none() && !dry_run && (from.is_none() || to.is_none()) {
                return Err("provide both --from and --to to bound downloads; use --dry-run to estimate a wider range".into());
            }
            if matches!(dataset, Dataset::FillsPerp)
                && venue.is_none()
                && !matches!(profile, Some(IngestionProfile::Full))
            {
                return Err(
                    "--venue is required for fills-perp downloads to avoid acquiring every venue"
                        .into(),
                );
            }
            let files = list(dataset)
                .await?
                .into_iter()
                .filter(|f| {
                    f.kind == "file"
                        && selected(&f.path, &from, &to)
                        && venue
                            .as_ref()
                            .is_none_or(|v| f.path.split('/').any(|part| part == v))
                })
                .collect::<Vec<_>>();
            if files.is_empty() {
                return Err("no source files match the selected dataset, dates, and venue".into());
            }
            if concurrency == 0 {
                return Err("--concurrency must be at least 1".into());
            }
            let bytes: u64 = files.iter().map(|f| f.size).sum();
            println!(
                "revision {REVISION}: {} files, estimated_raw_partition_bytes={bytes}, estimated_maximum_download_bytes={bytes} ({:.2} GiB), max_concurrent_downloads={}",
                files.len(),
                bytes as f64 / 1024_f64.powi(3),
                concurrency.min(8)
            );
            if dry_run {
                for f in files {
                    println!("{}\t{} bytes", f.path, f.size);
                }
                return Ok(());
            }
            tokio::fs::create_dir_all(&output).await?;
            let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(concurrency.min(8)));
            let client = reqwest::Client::builder()
                .user_agent("execution-intelligence/0.1")
                .build()?;
            let started_at = Utc::now();
            let timer = Instant::now();
            let selected_count = files.len();
            let run_id = format!("{}-{}", started_at.timestamp_micros(), std::process::id());
            let profile_name = profile.map(|value| value.label().to_string());
            append_ingestion_run(
                &output,
                &IngestionRun {
                    run_id: run_id.clone(),
                    event: "started".into(),
                    dataset: dataset.folder().into(),
                    profile: profile_name.clone(),
                    status: "running".into(),
                    started_at: started_at.to_rfc3339(),
                    finished_at: None,
                    files_selected: files.len(),
                    bytes_selected: bytes,
                    bytes_transferred: 0,
                    duration_ms: None,
                    throughput_bytes_per_second: None,
                    error: None,
                },
            )
            .await?;
            let results = futures_util::stream::iter(files.into_iter().map(|entry| {
                let sem = sem.clone();
                let client = client.clone();
                let output = output.clone();
                async move {
                    let _permit = sem.acquire_owned().await.map_err(|error| FetchError {
                        message: error.to_string(),
                        transient: false,
                    })?;
                    fetch(client, entry, &output).await
                }
            }))
            .buffer_unordered(concurrency.min(8))
            .collect::<Vec<_>>()
            .await;
            let elapsed = timer.elapsed();
            let downloaded = results
                .iter()
                .filter_map(|result| result.as_ref().ok())
                .map(|result| result.bytes_downloaded)
                .sum::<u64>();
            let errors = results
                .into_iter()
                .filter_map(Result::err)
                .map(|error| error.to_string())
                .collect::<Vec<_>>();
            let error = (!errors.is_empty()).then(|| errors.join("; "));
            let elapsed_seconds = elapsed.as_secs_f64();
            let status = if error.is_some() {
                "failed"
            } else {
                "completed"
            };
            append_ingestion_run(
                &output,
                &IngestionRun {
                    run_id,
                    event: "finished".into(),
                    dataset: dataset.folder().into(),
                    profile: profile_name,
                    status: status.into(),
                    started_at: started_at.to_rfc3339(),
                    finished_at: Some(Utc::now().to_rfc3339()),
                    files_selected: selected_count,
                    bytes_selected: bytes,
                    bytes_transferred: downloaded,
                    duration_ms: Some(elapsed.as_millis()),
                    throughput_bytes_per_second: (elapsed_seconds > 0.0)
                        .then_some(downloaded as f64 / elapsed_seconds),
                    error: error.clone(),
                },
            )
            .await?;
            println!(
                "ingestion {status}: downloaded {downloaded} bytes in {:.2}s ({:.0} bytes/s)",
                elapsed_seconds,
                if elapsed_seconds > 0.0 {
                    downloaded as f64 / elapsed_seconds
                } else {
                    0.0
                }
            );
            if let Some(error) = error {
                return Err(error.into());
            }
        }
        Command::Import {
            dataset,
            input,
            venue,
            output,
        } => import_local(dataset, &input, venue.as_deref(), &output)?,
    }
    Ok(())
}

fn validate_date_range(
    from: &Option<String>,
    to: &Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    let parse = |value: &str| {
        chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
            .map_err(|_| format!("invalid date {value:?}; expected YYYY-MM-DD"))
    };
    if let (Some(from), Some(to)) = (from, to)
        && parse(from)? > parse(to)?
    {
        return Err("--from must be on or before --to".into());
    }
    Ok(())
}

async fn append_ingestion_run(
    output: &Path,
    run: &IngestionRun,
) -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = output.join("../manifests");
    tokio::fs::create_dir_all(&manifest_dir).await?;
    let path = manifest_dir.join("ingestion_runs.jsonl");
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .await?;
    let mut row = serde_json::to_vec(run)?;
    row.push(b'\n');
    tokio::io::AsyncWriteExt::write_all(&mut file, &row).await?;
    tokio::io::AsyncWriteExt::flush(&mut file).await?;
    Ok(())
}

fn append_ingestion_run_sync(output: &Path, run: &IngestionRun) -> std::io::Result<()> {
    let manifest_dir = output.join("../manifests");
    fs::create_dir_all(&manifest_dir)?;
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(manifest_dir.join("ingestion_runs.jsonl"))?;
    serde_json::to_writer(&mut file, run)?;
    file.write_all(b"\n")?;
    file.flush()
}

fn materialize(data_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let count = execution_storage::reconstruct(data_dir)?;
    println!(
        "materialized {count} parent orders to {}/processed/executions.parquet",
        data_dir.display()
    );
    Ok(())
}

fn benchmark(data_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let twap_files = execution_normalization::parquet_files(&data_dir.join("raw/twap_fills"))?;
    if twap_files.is_empty() {
        return Err(format!(
            "no TWAP Parquet partitions found under {}/raw/twap_fills",
            data_dir.display()
        )
        .into());
    }
    let input_bytes = ["twap_fills", "fills_perp"]
        .into_iter()
        .map(|dataset| execution_normalization::parquet_files(&data_dir.join("raw").join(dataset)))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .filter_map(|file| fs::metadata(file).ok().map(|metadata| metadata.len()))
        .sum::<u64>();
    let timer = Instant::now();
    let count = execution_storage::reconstruct(data_dir)?;
    let elapsed = timer.elapsed().as_secs_f64();
    let throughput = if elapsed > 0.0 {
        count as f64 / elapsed
    } else {
        0.0
    };
    println!(
        "benchmark=reconstruction\nexecutions={count}\ninput_bytes={input_bytes}\nelapsed_seconds={elapsed:.3}\nexecutions_per_second={throughput:.1}\ninput_bytes_per_second={:.0}",
        if elapsed > 0.0 {
            input_bytes as f64 / elapsed
        } else {
            0.0
        }
    );
    Ok(())
}

fn validate_data(
    data_dir: &Path,
    requested: Option<Dataset>,
) -> Result<(), Box<dyn std::error::Error>> {
    let raw_root = data_dir.join("raw");
    let datasets = requested.map_or_else(
        || vec![Dataset::TwapFills, Dataset::FillsPerp],
        |dataset| vec![dataset],
    );
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for dataset in datasets {
        let root = raw_root.join(dataset.folder());
        let files = execution_normalization::parquet_files(&root)?;
        for file in files {
            let relative = file.strip_prefix(&raw_root)?;
            let manifest_path = data_dir.join("manifests").join(format!(
                "{}.json",
                relative.to_string_lossy().replace('/', "_")
            ));
            let result = (|| -> Result<u64, Box<dyn std::error::Error>> {
                let manifest: Manifest = serde_json::from_slice(&fs::read(&manifest_path)?)?;
                let actual_size = fs::metadata(&file)?.len();
                if actual_size != manifest.size {
                    return Err(format!(
                        "size mismatch: manifest {}, file {actual_size}",
                        manifest.size
                    )
                    .into());
                }
                let actual_hash = sha256_file(&file)?;
                if actual_hash != manifest.sha256 {
                    return Err("SHA-256 mismatch".into());
                }
                execution_storage::validate_parquet_file(&file)
            })();
            match result {
                Ok(rows) => {
                    checked += 1;
                    println!(
                        "valid {} rows={} bytes={}",
                        file.display(),
                        rows,
                        fs::metadata(&file)?.len()
                    );
                }
                Err(error) => failures.push(format!("{}: {error}", file.display())),
            }
        }
    }
    println!("validated_files={checked}\nfailed_files={}", failures.len());
    for failure in &failures {
        eprintln!("invalid {failure}");
    }
    if failures.is_empty() && checked > 0 {
        Ok(())
    } else if failures.is_empty() {
        Err("no raw Parquet files found to validate".into())
    } else {
        Err(format!("{} Parquet validation(s) failed", failures.len()).into())
    }
}

fn status(data_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    println!("data_dir={}", data_dir.display());
    for directory in ["raw", "normalized", "rejected", "processed"] {
        let (files, bytes) = parquet_inventory(&data_dir.join(directory))?;
        println!("{directory}_files={files}\n{directory}_bytes={bytes}");
    }
    let manifests = data_dir.join("manifests");
    let manifest_count = fs::read_dir(&manifests)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .count();
    println!("manifest_files={manifest_count}");
    let runs_path = manifests.join("ingestion_runs.jsonl");
    if let Ok(contents) = fs::read_to_string(runs_path) {
        let runs = contents
            .lines()
            .filter_map(|line| serde_json::from_str::<IngestionRun>(line).ok())
            .collect::<Vec<_>>();
        println!("ingestion_run_events={}", runs.len());
        for run in runs.iter().rev().take(10).rev() {
            println!(
                "run={} dataset={} profile={} event={} status={} files={} bytes={} duration_ms={} bytes_per_second={} error={}",
                run.run_id,
                run.dataset,
                run.profile.as_deref().unwrap_or("custom"),
                run.event,
                run.status,
                run.files_selected,
                run.bytes_transferred,
                run.duration_ms
                    .map_or_else(|| "-".into(), |value| value.to_string()),
                run.throughput_bytes_per_second
                    .map_or_else(|| "-".into(), |value| format!("{value:.0}")),
                run.error.as_deref().unwrap_or("-")
            );
        }
    } else {
        println!("ingestion_run_events=0");
    }
    Ok(())
}

fn parquet_inventory(root: &Path) -> std::io::Result<(usize, u64)> {
    let mut files = 0usize;
    let mut bytes = 0u64;
    if !root.exists() {
        return Ok((files, bytes));
    }
    for entry in fs::read_dir(root)? {
        let path = entry?.path();
        if path.is_dir() {
            let (nested_files, nested_bytes) = parquet_inventory(&path)?;
            files += nested_files;
            bytes += nested_bytes;
        } else if path.extension().is_some_and(|ext| ext == "parquet") {
            files += 1;
            bytes += fs::metadata(path)?.len();
        }
    }
    Ok((files, bytes))
}

async fn list(dataset: Dataset) -> Result<Vec<Entry>, Box<dyn std::error::Error>> {
    let url = format!(
        "{TREE_API}/{REVISION}/{}?recursive=true&expand=true",
        dataset.folder()
    );
    let mut cursor: Option<String> = None;
    let mut all = Vec::new();
    loop {
        let req = if let Some(c) = &cursor {
            reqwest::Client::new().get(c)
        } else {
            reqwest::Client::new().get(&url)
        };
        let response = req.send().await?;
        let next = response
            .headers()
            .get("link")
            .and_then(|v| v.to_str().ok())
            .and_then(parse_next_link);
        let mut page: Vec<Entry> = response.error_for_status()?.json().await?;
        all.append(&mut page);
        if next.is_none() {
            break;
        }
        cursor = next;
    }
    Ok(all)
}
fn parse_next_link(link: &str) -> Option<String> {
    link.split(',')
        .find(|part| part.contains("rel=\"next\""))
        .and_then(|part| part.split('<').nth(1))
        .and_then(|part| part.split('>').next())
        .map(str::to_string)
}
fn selected(path: &str, from: &Option<String>, to: &Option<String>) -> bool {
    let key = path
        .rsplit('_')
        .next()
        .unwrap_or("")
        .trim_end_matches(".parquet");
    let start = if key.len() == 7 {
        format!("{key}-01")
    } else {
        key.to_string()
    };
    let end = if key.len() == 7 {
        format!("{key}-31")
    } else {
        key.to_string()
    };
    from.as_ref().is_none_or(|f| end.as_str() >= f.as_str())
        && to.as_ref().is_none_or(|t| start.as_str() <= t.as_str())
}

fn import_local(
    dataset: Dataset,
    input: &Path,
    venue: Option<&str>,
    output: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    if matches!(dataset, Dataset::FillsPerp) && venue.is_none() {
        return Err("--venue is required for local fills-perp imports".into());
    }
    let files = local_parquet_files(input)?;
    if files.is_empty() {
        return Err(format!("no Parquet files found at {}", input.display()).into());
    }
    let bytes_selected = files
        .iter()
        .filter_map(|file| fs::metadata(file).ok().map(|metadata| metadata.len()))
        .sum();
    let started_at = Utc::now();
    let timer = Instant::now();
    let run_id = format!("{}-{}", started_at.timestamp_micros(), std::process::id());
    append_ingestion_run_sync(
        output,
        &IngestionRun {
            run_id: run_id.clone(),
            event: "started".into(),
            dataset: dataset.folder().into(),
            profile: Some("local-import".into()),
            status: "running".into(),
            started_at: started_at.to_rfc3339(),
            finished_at: None,
            files_selected: files.len(),
            bytes_selected,
            bytes_transferred: 0,
            duration_ms: None,
            throughput_bytes_per_second: None,
            error: None,
        },
    )?;
    let result = import_local_files(dataset, &files, venue, output);
    let elapsed = timer.elapsed();
    let bytes_imported = result.as_ref().copied().unwrap_or(0);
    let error = result.as_ref().err().map(ToString::to_string);
    append_ingestion_run_sync(
        output,
        &IngestionRun {
            run_id,
            event: "finished".into(),
            dataset: dataset.folder().into(),
            profile: Some("local-import".into()),
            status: if error.is_some() {
                "failed"
            } else {
                "completed"
            }
            .into(),
            started_at: started_at.to_rfc3339(),
            finished_at: Some(Utc::now().to_rfc3339()),
            files_selected: files.len(),
            bytes_selected,
            bytes_transferred: bytes_imported,
            duration_ms: Some(elapsed.as_millis()),
            throughput_bytes_per_second: (elapsed.as_secs_f64() > 0.0)
                .then_some(bytes_imported as f64 / elapsed.as_secs_f64()),
            error,
        },
    )?;
    result?;
    println!(
        "imported {} files from {} bytes in {:.2}s",
        files.len(),
        bytes_imported,
        elapsed.as_secs_f64()
    );
    Ok(())
}

fn import_local_files(
    dataset: Dataset,
    files: &[PathBuf],
    venue: Option<&str>,
    output: &Path,
) -> Result<u64, Box<dyn std::error::Error>> {
    let mut bytes_imported = 0u64;
    for file in files {
        let name = file.file_name().ok_or("input file has no name")?;
        let prefix = match dataset {
            Dataset::TwapFills => "twap_fills_",
            Dataset::FillsPerp => "fills_perp_",
        };
        if !name.to_string_lossy().starts_with(prefix) {
            return Err(format!("unexpected partition name: {}", name.to_string_lossy()).into());
        }
        let relative = match dataset {
            Dataset::TwapFills => PathBuf::from(dataset.folder()).join(name),
            Dataset::FillsPerp => PathBuf::from(dataset.folder())
                .join(venue.unwrap())
                .join(name),
        };
        let destination = output.join(&relative);
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let sha = sha256_file(file)?;
        if destination.exists() && sha256_file(&destination)? == sha {
            println!("verified-size and checksum skip {}", relative.display());
            continue;
        }
        std::fs::copy(file, &destination)?;
        let size = std::fs::metadata(&destination)?.len();
        bytes_imported += size;
        let manifest = Manifest {
            repository: "local-import".into(),
            revision: "unresolved-local".into(),
            path: relative.to_string_lossy().into_owned(),
            size,
            sha256: sha,
            retrieved_at: chrono::Utc::now().to_rfc3339(),
        };
        let manifest_path = output.join("../manifests").join(format!(
            "{}.json",
            relative.to_string_lossy().replace('/', "_")
        ));
        std::fs::create_dir_all(manifest_path.parent().unwrap())?;
        std::fs::write(manifest_path, serde_json::to_vec_pretty(&manifest)?)?;
        println!("imported {}", destination.display());
    }
    Ok(bytes_imported)
}
fn local_parquet_files(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    if root.is_file() {
        return Ok(if root.extension().is_some_and(|e| e == "parquet") {
            vec![root.to_path_buf()]
        } else {
            Vec::new()
        });
    }
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root)? {
        let path = entry?.path();
        if path.is_dir() {
            out.extend(local_parquet_files(&path)?)
        } else if path.extension().is_some_and(|e| e == "parquet") {
            out.push(path)
        }
    }
    out.sort();
    Ok(out)
}
fn sha256_file(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

async fn inspect(dataset: Dataset) -> Result<(), Box<dyn std::error::Error>> {
    let url = format!(
        "https://datasets-server.huggingface.co/rows?dataset={REPO}&config={}&split=train&offset=0&length=1",
        dataset.folder()
    );
    let value: serde_json::Value = reqwest::get(url).await?.error_for_status()?.json().await?;
    println!("dataset={}\nrevision={}\n", dataset.folder(), REVISION);
    for col in value["features"]
        .as_array()
        .ok_or("preview schema unavailable")?
    {
        println!(
            "{}\t{}",
            col["name"].as_str().unwrap_or("?"),
            col["type"]["dtype"].as_str().unwrap_or("unknown")
        );
    }
    println!(
        "\nSample row from remote dataset preview:\n{}",
        serde_json::to_string_pretty(&value["rows"][0]["row"])?
    );
    Ok(())
}

async fn fetch(
    client: reqwest::Client,
    entry: Entry,
    root: &Path,
) -> Result<FetchResult, FetchError> {
    let destination = root.join(&entry.path);
    if destination.exists() {
        let meta = tokio::fs::metadata(&destination)
            .await
            .map_err(|error| FetchError {
                message: error.to_string(),
                transient: false,
            })?;
        let manifest_path = root
            .join("../manifests")
            .join(format!("{}.json", entry.path.replace('/', "_")));
        let expected_hash = entry
            .lfs
            .as_ref()
            .map(|lfs| lfs.oid.as_str().to_owned())
            .or_else(|| {
                fs::read(&manifest_path)
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
                    .map(|manifest| manifest.sha256)
            });
        let existing_sha = (meta.len() == entry.size)
            .then(|| sha256_file(&destination).ok())
            .flatten();
        if existing_sha
            .as_deref()
            .zip(expected_hash.as_deref())
            .is_some_and(|(actual, expected)| actual == expected)
        {
            let manifest_matches = fs::read(&manifest_path)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
                .is_some_and(|manifest| {
                    manifest.sha256 == existing_sha.as_deref().unwrap_or_default()
                        && manifest.size == meta.len()
                        && manifest.revision == REVISION
                });
            if !manifest_matches {
                let manifest = Manifest {
                    repository: REPO.into(),
                    revision: REVISION.into(),
                    path: entry.path.clone(),
                    size: meta.len(),
                    sha256: existing_sha.unwrap(),
                    retrieved_at: Utc::now().to_rfc3339(),
                };
                if let Some(parent) = manifest_path.parent() {
                    tokio::fs::create_dir_all(parent)
                        .await
                        .map_err(|error| FetchError {
                            message: error.to_string(),
                            transient: false,
                        })?;
                }
                tokio::fs::write(
                    manifest_path,
                    serde_json::to_vec_pretty(&manifest).map_err(|error| FetchError {
                        message: error.to_string(),
                        transient: false,
                    })?,
                )
                .await
                .map_err(|error| FetchError {
                    message: error.to_string(),
                    transient: false,
                })?;
            }
            println!("verified-checksum skip {}", entry.path);
            return Ok(FetchResult {
                bytes_downloaded: 0,
            });
        }
    }
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|error| FetchError {
                message: error.to_string(),
                transient: false,
            })?;
    }
    let temp = destination.with_extension("parquet.part");
    for attempt in 0..5 {
        let _ = tokio::fs::remove_file(&temp).await;
        let url = format!(
            "https://huggingface.co/datasets/{REPO}/resolve/{REVISION}/{}",
            entry.path
        );
        let result = async {
            let mut response = client.get(&url).send().await.map_err(|error| FetchError {
                message: error.to_string(),
                transient: true,
            })?;
            let status = response.status();
            if !status.is_success() {
                return Err(FetchError {
                    message: format!("download returned HTTP {status} for {}", entry.path),
                    transient: status.as_u16() == 408
                        || status.as_u16() == 429
                        || status.is_server_error(),
                });
            }
            let mut file = tokio::fs::File::create(&temp)
                .await
                .map_err(|error| FetchError {
                    message: error.to_string(),
                    transient: false,
                })?;
            let mut hash = Sha256::new();
            let mut written = 0u64;
            while let Some(chunk) = response.chunk().await.map_err(|error| FetchError {
                message: error.to_string(),
                transient: true,
            })? {
                written += chunk.len() as u64;
                hash.update(&chunk);
                tokio::io::AsyncWriteExt::write_all(&mut file, &chunk)
                    .await
                    .map_err(|error| FetchError {
                        message: error.to_string(),
                        transient: false,
                    })?;
            }
            tokio::io::AsyncWriteExt::flush(&mut file)
                .await
                .map_err(|error| FetchError {
                    message: error.to_string(),
                    transient: false,
                })?;
            drop(file);
            let sha = hash
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            if written != entry.size || entry.lfs.as_ref().is_some_and(|lfs| sha != lfs.oid) {
                return Err(FetchError {
                    message: format!(
                        "integrity mismatch for {}: {} bytes, sha256 {sha}",
                        entry.path, written
                    ),
                    transient: true,
                });
            }
            tokio::fs::rename(&temp, &destination)
                .await
                .map_err(|error| FetchError {
                    message: error.to_string(),
                    transient: false,
                })?;
            let manifest = Manifest {
                repository: REPO.into(),
                revision: REVISION.into(),
                path: entry.path.clone(),
                size: written,
                sha256: sha,
                retrieved_at: chrono::Utc::now().to_rfc3339(),
            };
            let path = root
                .join("../manifests")
                .join(format!("{}.json", entry.path.replace('/', "_")));
            tokio::fs::create_dir_all(path.parent().unwrap())
                .await
                .map_err(|error| FetchError {
                    message: error.to_string(),
                    transient: false,
                })?;
            tokio::fs::write(
                path,
                serde_json::to_vec_pretty(&manifest).map_err(|error| FetchError {
                    message: error.to_string(),
                    transient: false,
                })?,
            )
            .await
            .map_err(|error| FetchError {
                message: error.to_string(),
                transient: false,
            })?;
            println!("ingested {}", entry.path);
            Ok::<FetchResult, FetchError>(FetchResult {
                bytes_downloaded: written,
            })
        }
        .await;
        match result {
            Ok(result) => return Ok(result),
            Err(error) => {
                let _ = tokio::fs::remove_file(&temp).await;
                if !error.transient || attempt == 4 {
                    return Err(error);
                }
                let delay = Duration::from_secs(2u64.pow(attempt));
                eprintln!(
                    "attempt {} failed: {}; retrying in {} seconds",
                    attempt + 1,
                    error,
                    delay.as_secs()
                );
                tokio::time::sleep(delay).await;
            }
        }
    }
    unreachable!()
}
