use clap::{Parser, Subcommand, ValueEnum};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::Duration,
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
        #[arg(long)]
        profile: Option<String>,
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
}

#[derive(Clone, Copy, ValueEnum)]
enum Dataset {
    TwapFills,
    FillsPerp,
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
        Command::Ingest {
            dataset,
            profile,
            from,
            to,
            venue,
            output,
            concurrency,
            dry_run,
        } => {
            let dataset = dataset.unwrap_or(Dataset::TwapFills);
            let (from, to, venue) = if profile.as_deref() == Some("starter") {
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
            } else if profile.is_some() {
                return Err("unknown profile; supported profile: starter".into());
            } else {
                (from, to, venue)
            };
            if !dry_run && (from.is_none() || to.is_none()) {
                return Err("provide both --from and --to to bound downloads; use --dry-run to estimate a wider range".into());
            }
            if matches!(dataset, Dataset::FillsPerp) && venue.is_none() {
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
            let bytes: u64 = files.iter().map(|f| f.size).sum();
            println!(
                "revision {REVISION}: {} files, {:.2} GiB",
                files.len(),
                bytes as f64 / 1024_f64.powi(3)
            );
            if dry_run {
                for f in files {
                    println!("{}\t{} bytes", f.path, f.size);
                }
                return Ok(());
            }
            if concurrency == 0 {
                return Err("--concurrency must be at least 1".into());
            }
            tokio::fs::create_dir_all(&output).await?;
            let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(concurrency.min(8)));
            let client = reqwest::Client::builder()
                .user_agent("execution-intelligence/0.1")
                .build()?;
            let results = futures_util::stream::iter(files.into_iter().map(|entry| {
                let sem = sem.clone();
                let client = client.clone();
                let output = output.clone();
                async move {
                    let _permit = sem.acquire_owned().await?;
                    fetch(client, entry, &output).await
                }
            }))
            .buffer_unordered(concurrency.min(8))
            .collect::<Vec<_>>()
            .await;
            for r in results {
                if let Err(e) = r {
                    return Err(e.to_string().into());
                }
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
        let sha = sha256_file(&file)?;
        if destination.exists() && sha256_file(&destination)? == sha {
            println!("verified-size and checksum skip {}", relative.display());
            continue;
        }
        std::fs::copy(&file, &destination)?;
        let size = std::fs::metadata(&destination)?.len();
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
    Ok(())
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
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let destination = root.join(&entry.path);
    if destination.exists() {
        let meta = tokio::fs::metadata(&destination).await?;
        if meta.len() == entry.size {
            println!("verified-size skip {}", entry.path);
            return Ok(());
        }
    }
    if let Some(parent) = destination.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let temp = destination.with_extension("parquet.part");
    for attempt in 0..5 {
        let url = format!(
            "https://huggingface.co/datasets/{REPO}/resolve/{REVISION}/{}",
            entry.path
        );
        let result = async {
            let mut response = client.get(&url).send().await?.error_for_status()?;
            let mut file = tokio::fs::File::create(&temp).await?;
            let mut hash = Sha256::new();
            let mut written = 0u64;
            while let Some(chunk) = response.chunk().await? {
                written += chunk.len() as u64;
                hash.update(&chunk);
                tokio::io::AsyncWriteExt::write_all(&mut file, &chunk).await?;
            }
            tokio::io::AsyncWriteExt::flush(&mut file).await?;
            drop(file);
            let sha = hash
                .finalize()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>();
            if written != entry.size || entry.lfs.as_ref().is_some_and(|lfs| sha != lfs.oid) {
                return Err(format!(
                    "integrity mismatch for {}: {} bytes, sha256 {sha}",
                    entry.path, written
                )
                .into());
            }
            tokio::fs::rename(&temp, &destination).await?;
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
            tokio::fs::create_dir_all(path.parent().unwrap()).await?;
            tokio::fs::write(path, serde_json::to_vec_pretty(&manifest)?).await?;
            println!("ingested {}", entry.path);
            Ok::<(), Box<dyn std::error::Error + Send + Sync>>(())
        }
        .await;
        if result.is_ok() {
            return Ok(());
        }
        if attempt == 4 {
            return result;
        }
        eprintln!(
            "attempt {} failed: {}; retrying",
            attempt + 1,
            result.unwrap_err()
        );
        tokio::time::sleep(Duration::from_secs(2u64.pow(attempt))).await;
    }
    unreachable!()
}
