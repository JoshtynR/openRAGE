//! Resumable GTA VI GLB/DDS export for use by external engines.
//! Unreadable resources are recorded in JSONL manifests rather than stopping the run.

use std::collections::{HashSet, HashMap};
use rayon::prelude::*;
use std::time::Instant;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result, ensure};
use rage_formats::texture::dds;
use rage_formats::ttpf::Pool;
use rage_rpf::vfs::Node;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::models::{self, LoadedModel};

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Limit the model source files and unique texture keys attempted per run.
    pub limit: Option<usize>,
    /// Worker count; None uses available parallelism.
    pub threads: Option<usize>,
    pub world_only: bool,
    /// Overwrite existing files, otherwise resume by skipping nonempty outputs.
    pub overwrite: bool,
    pub skip_models: bool,
    pub skip_textures: bool,
    pub skip_world: bool,
}

/// Stable ID avoids collisions when archives contain the same file names.
pub(crate) fn source_id(source: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(source.as_bytes());
    format!("{:x}", hasher.finalize())[..24].to_owned()
}

pub(crate) fn json_file(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("json.part");
    let file = File::create(&temp).with_context(|| format!("creating {}", temp.display()))?;
    let mut writer = BufWriter::new(file);
    serde_json::to_writer_pretty(&mut writer, value)?;
    writer.flush()?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(&temp, path)?;
    Ok(())
}

fn binary_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = path.with_extension("part");
    fs::write(&temp, bytes).with_context(|| format!("writing {}", temp.display()))?;
    if path.exists() {
        fs::remove_file(path)?;
    }
    fs::rename(&temp, path)?;
    Ok(())
}

fn already_written(path: &Path, overwrite: bool) -> bool {
    !overwrite && fs::metadata(path).is_ok_and(|m| m.len() > 0)
}

fn json_line(writer: &mut BufWriter<File>, value: &Value) -> Result<()> {
    serde_json::to_writer(&mut *writer, value)?;
    writer.write_all(b"\n")?;
    Ok(())
}

fn manifest(out: &Path, name: &str) -> Result<BufWriter<File>> {
    let dir = out.join("manifests");
    fs::create_dir_all(&dir)?;
    Ok(BufWriter::new(File::create(dir.join(format!("{name}.jsonl")))?))
}

fn materials(model: &LoadedModel, source: &str, asset: &str) -> Value {
    let drawables: Vec<Value> = model.drawables.iter().map(|(name, drawable)| {
        let shaders: Vec<Value> = drawable.shaders.iter().map(|shader| json!({
            "shader_hash": format!("{:08x}", shader.name_hash),
            "texture_keys": shader.textures,
            "samplers": shader.samplers.iter().map(|(parameter, key)| json!({
                "parameter_hash": format!("{parameter:08x}"),
                "texture_key": key
            })).collect::<Vec<_>>()
        })).collect();
        json!({
            "name": name,
            "vertices": drawable.vertex_count(),
            "triangles": drawable.triangle_count(),
            "shaders": shaders
        })
    }).collect();
    json!({
        "asset": asset,
        "source": source,
        "coordinate_system": "OpenRAGE glTF writer transforms axes",
        "drawables": drawables
    })
}

fn archetype_hash(name: &str) -> u32 {
    name.strip_prefix("hash_")
        .and_then(|hex| u32::from_str_radix(hex, 16).ok())
        .unwrap_or_else(|| rage_core::hash::joaat(name))
}

fn one_model(
    out: &Path, source: &str, suffix: &str, model_name: &str, model: &LoadedModel, overwrite: bool,
) -> Result<Value> {
    let asset = source_id(&format!("{source}#{suffix}"));
    let glb_path = out.join("models").join(format!("{asset}.glb"));
    let mat_path = out.join("materials").join(format!("{asset}.json"));
    let resume = already_written(&glb_path, overwrite);
    if !resume {
        let glb = models::to_glb(model, model_name, &model.default_look())
            .context("model contains no exportable geometry")?;
        binary_file(&glb_path, &glb)?;
    }
    if !already_written(&mat_path, overwrite) {
        json_file(&mat_path, &materials(model, source, &asset))?;
    }
    Ok(json!({
        "source": source, "member": suffix, "asset": asset,
        "model_name": model_name, "model_hash": format!("{:08x}", archetype_hash(model_name)),
        "glb": format!("models/{asset}.glb"),
        "material": format!("materials/{asset}.json"),
        "status": if resume { "existing" } else { "written" }
    }))
}

fn export_models(game: &Path, out: &Path, options: Options, refs: Option<&(HashSet<u32>, HashMap<String, HashMap<usize, u32>>, usize)>, texture_keys: &mut HashSet<u64>, cancel: &AtomicBool, progress: &mut (dyn FnMut(String) + Send)) -> Result<Value> {
    let path = crate::index_path(game).context("could not locate the game index")?;
    ensure!(path.exists(), "missing search index; run openrage --game <DIR> index first");
    let index = rage_index::Index::open(&path)?;
    ensure!(index.is_complete()?, "the search index is incomplete; run openrage index again");
    let mut files = index.files_with_extensions(&[".#dr", ".#ft", ".#dd"])?;
    if let Some((wanted, dictionaries, _)) = refs {
        files.retain(|(name, path)| {
            if path.to_ascii_lowercase().ends_with(".#dd") { dictionaries.contains_key(path) }
            else { wanted.contains(&archetype_hash(name.rsplit_once('.').map_or(name.as_str(), |(stem, _)| stem))) }
        });
    }
    files.sort_by(|a, b| a.1.cmp(&b.1));
    let selected = files.len().min(options.limit.unwrap_or(usize::MAX));
    let mut log = manifest(out, if options.world_only { "world-models" } else { "models" })?;
    let mut resolved = HashSet::<u32>::new();
    let (mut written, mut existing, mut failed) = (0usize, 0usize, 0usize);

    let started = Instant::now();
    let mut processed = 0usize;
    // Keep a bounded number of archives open, and process their entries in parallel.
    let mut archives = std::collections::BTreeMap::<String, Vec<String>>::new();
    for (_, source) in files.into_iter().take(selected) {
        let archive = source.rsplit_once(".rpf/").map(|(a, _)| format!("{a}.rpf")).unwrap_or_default();
        archives.entry(archive).or_default().push(source);
    }
    let archive_count = archives.len();
    let archives: Vec<_> = archives.into_iter().collect();
    {
    let record = std::sync::Mutex::new(|source: String, result: Result<Vec<Value>>| -> Result<()> {
        processed += 1;
        match result {
            Ok(items) => for item in items {
                match item["status"].as_str() {
                    Some("existing") => existing += 1,
                    Some("written") => written += 1,
                    _ => failed += 1,
                }
                if matches!(item["status"].as_str(), Some("written" | "existing")) {
                    if let Some(hash) = item["model_hash"].as_str().and_then(|h| u32::from_str_radix(h, 16).ok()) { resolved.insert(hash); }
                    if options.world_only {
                        if let Some(path) = item["material"].as_str() {
                            let mat: Value = serde_json::from_reader(File::open(out.join(path))?)?;
                            if let Some(drawables) = mat["drawables"].as_array() { for d in drawables { if let Some(shaders) = d["shaders"].as_array() { for shader in shaders {
                                if let Some(keys) = shader["texture_keys"].as_array() { texture_keys.extend(keys.iter().filter_map(Value::as_u64)); }
                                if let Some(samplers) = shader["samplers"].as_array() { texture_keys.extend(samplers.iter().filter_map(|s| s["texture_key"].as_u64())); }
                            } } } }
                        }
                    }
                }
                json_line(&mut log, &item)?;
            },
            Err(error) => {
                failed += 1;
                json_line(&mut log, &json!({
                    "source": source, "status": "failed", "error": error.to_string()
                }))?;
            }
        }
        log.flush()?;
        let rate = processed as f64 / started.elapsed().as_secs_f64().max(0.001);
        let eta = (selected.saturating_sub(processed) as f64 / rate.max(0.001)) as u64;
        progress(format!("Models: {processed}/{selected} sources — {written} written, {existing} existing, {failed} failed — {rate:.1}/s, ETA {}m {}s", eta / 60, eta % 60));
        Ok(())
    });
    for batch in archives.chunks(rayon::current_num_threads().clamp(1, 4)) {
        if cancel.load(Ordering::Relaxed) { break; }
        let record = &record;
        batch.par_iter().try_for_each(|(archive, sources)| -> Result<()> {
            let opened = match rage_mods::resolve(game, archive, None) {
                Ok((Node::Rpf9Dir(rpf, _), _)) => rpf.entries().ok().map(|entries| (rpf, entries)),
                _ => None,
            };
            sources.par_iter().try_for_each(|source| -> Result<()> {
        if cancel.load(Ordering::Relaxed) { return Ok(()); }
        let source = source.clone();
        let result: Result<Vec<Value>> = (|| {
            // Fall back to the original resolver if a grouped lookup fails.
            let grouped = opened.as_ref().and_then(|(rpf, entries)| {
                let (_, file) = source.rsplit_once(".rpf/")?;
                Some((rpf, rpf.find(entries, file)?))
            });
            if source.to_ascii_lowercase().ends_with(".#dd") {
                let drawables = if let Some((rpf, entry)) = grouped {
                    crate::gta6_models::load(rpf, entry)?
                } else {
                    let (Node::Rpf9File(rpf, entry), _) = rage_mods::resolve(game, &source, None)?
                    else { anyhow::bail!("not an RPF9 model dictionary"); };
                    crate::gta6_models::load(&rpf, entry)?
                };
                let mut outputs = Vec::new();
                for (i, (name, drawable)) in drawables.into_iter().enumerate() {
                    if cancel.load(Ordering::Relaxed) { break; }
                    let hash = if let Some((_, dictionaries, _)) = refs {
                        let Some(hash) = dictionaries.get(&source).and_then(|d| d.get(&i)) else { continue; };
                        *hash
                    } else { archetype_hash(&name) };
                    let suffix = format!("{i:04}_{name}");
                    let member = LoadedModel::from_drawables(vec![(name, drawable)]);
                    match one_model(out, &source, &suffix, &member.drawables[0].0, &member, options.overwrite) {
                        Ok(mut item) => { item["model_hash"] = json!(format!("{hash:08x}")); outputs.push(item); },
                        Err(error) => outputs.push(json!({
                            "source": source, "member": suffix, "status": "failed",
                            "error": error.to_string()
                        })),
                    }
                }
                ensure!(!outputs.is_empty(), "dictionary contains no drawables");
                Ok(outputs)
            } else {
                let model = if let Some((rpf, entry)) = grouped { models::load_gta6(game, rpf, entry, &source)? } else { models::load(game, None, &source)? };
                let filename = source.rsplit('/').next().unwrap_or(&source);
                let stem = filename.rsplit_once('.').map_or(filename, |(stem, _)| stem);
                Ok(vec![one_model(out, &source, "", stem, &model, options.overwrite)?])
            }
        })();
        let mut callback = record.lock().map_err(|_| anyhow::anyhow!("export manifest lock poisoned"))?;
        callback(source, result)
            })
        })?;
    }
    }
    log.flush()?;
    if let Some((wanted, _, scan_failures)) = refs {
        let mut missing: Vec<_> = wanted.difference(&resolved).map(|h| format!("{h:08x}")).collect();
        missing.sort();
        json_file(&out.join("manifests/world-dependencies.json"), &json!({"referenced_models": wanted.len(), "resolved_models": resolved.len(), "unresolved_or_not_exported": missing, "scan_failures": scan_failures, "texture_keys": texture_keys.len()}))?;
    }
    Ok(json!({ "source_files_selected": selected, "archive_groups": archive_count, "written": written, "existing": existing, "failed_items_or_sources": failed }))
}

fn export_textures(game: &Path, out: &Path, options: Options, wanted: Option<&HashSet<u64>>, cancel: &AtomicBool, progress: &mut (dyn FnMut(String) + Send)) -> Result<Value> {
    let mut pools = Vec::new();
    crate::detect::collect_archives(game, &["ttpf"], &mut pools);
    pools.sort();
    let mut log = manifest(out, if options.world_only { "world-textures" } else { "textures" })?;
    let mut seen = HashSet::new();
    let mut selected_keys = HashSet::new();
    let (mut attempted, mut written, mut existing, mut failed) = (0usize, 0usize, 0usize, 0usize);
    let started = Instant::now();
    for (pool_index, path) in pools.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) { break; }
        let pool = match Pool::open(path) {
            Ok(pool) => pool,
            Err(error) => {
                failed += 1;
                json_line(&mut log, &json!({
                    "pool": path.display().to_string(),
                    "error": error.to_string(), "status": "failed"
                }))?;
                continue;
            }
        };
        for (number, &key) in pool.keys().iter().enumerate() {
            if cancel.load(Ordering::Relaxed) { break; }

            if key == 0 || seen.contains(&key) || wanted.is_some_and(|w| !w.contains(&key)) { continue; }
            if !selected_keys.contains(&key) && selected_keys.len() >= options.limit.unwrap_or(usize::MAX) {
                continue;
            }
            selected_keys.insert(key);
            attempted += 1;
            if attempted.is_multiple_of(100) {
                let rate = attempted as f64 / started.elapsed().as_secs_f64().max(0.001);
                let fraction = (pool_index as f64 + number as f64 / pool.keys().len().max(1) as f64) / pools.len().max(1) as f64;
                let eta = (started.elapsed().as_secs_f64() * (1.0 - fraction) / fraction.max(0.0001)) as u64;
                progress(format!("Textures: pool {}/{}, {attempted} attempted — {written} written, {existing} existing, {failed} failed — {rate:.1}/s, rough ETA {}m {}s", pool_index + 1, pools.len(), eta / 60, eta % 60));
            }
            let asset = format!("{key:016x}");
            let file = out.join("textures").join(format!("{asset}.dds"));
            if already_written(&file, options.overwrite) {
                seen.insert(key);
                existing += 1;
                json_line(&mut log, &json!({
                    "key": asset, "file": format!("textures/{asset}.dds"),
                    "status": "existing", "pool": path.display().to_string(), "index": number
                }))?;
                continue;
            }
            match pool.texture_with_mips(number, None) {
                Ok(mut texture) => {
                    texture.name = asset.clone();
                    let bytes = dds::to_dds(&texture);
                    match binary_file(&file, &bytes) {
                        Ok(()) => {
                            seen.insert(key);
                            written += 1;
                            json_line(&mut log, &json!({
                                "key": asset, "file": format!("textures/{asset}.dds"),
                                "status": "written", "pool": path.display().to_string(),
                                "index": number, "width": texture.width, "height": texture.height,
                                "source_width": pool.descriptor(number).map(|d| d.width),
                                "source_height": pool.descriptor(number).map(|d| d.height),
                                "full_resolution": pool.descriptor(number).is_some_and(|d| {
                                    texture.width == d.width && texture.height == d.height
                                }),
                                "format": texture.format.name(), "mip_count": texture.levels
                            }))?;
                        }
                        Err(error) => {
                            failed += 1;
                            json_line(&mut log, &json!({
                                "key": asset, "status": "failed", "error": error.to_string()
                            }))?;
                        }
                    }
                }
                Err(error) => {
                    failed += 1;
                    json_line(&mut log, &json!({
                        "key": asset, "status": "failed", "pool": path.display().to_string(),
                        "index": number, "error": error.to_string()
                    }))?;
                }
            }
            if attempted.is_multiple_of(500) {
                eprintln!("Textures: {attempted} attempted, {written} written, {existing} existing, {failed} errors");
            }
        }
    }
    log.flush()?;
    if let Some(wanted) = wanted {
        let mut missing: Vec<_> = wanted.difference(&seen).map(|k| format!("{k:016x}")).collect(); missing.sort();
        json_file(&out.join("manifests/world-missing-textures.json"), &json!(missing))?;
    }
    Ok(json!({
        "pools_found": pools.len(), "unique_keys_selected": selected_keys.len(), "decode_attempts": attempted,
        "written": written, "existing": existing, "failed_attempts": failed
    }))
}

/// Exports supported resources from a locally readable GTA VI installation.
/// Output must be outside the game installation.
pub fn run(game: &Path, out: &Path, options: Options) -> Result<()> {
    run_with_progress(game, out, options, &AtomicBool::new(false), &mut |msg| eprintln!("{msg}"))
}

/// Shared CLI and GUI export entry point.
pub fn run_with_progress(game: &Path, out: &Path, options: Options, cancel: &AtomicBool, progress: &mut (dyn FnMut(String) + Send)) -> Result<()> {
    ensure!(crate::detect::is_gta6_dir(game), "this exporter supports GTA VI installations only");
    let game_abs = fs::canonicalize(game).context("could not resolve game directory")?;
    fs::create_dir_all(out)?;
    let out_abs = fs::canonicalize(out)?;
    ensure!(!out_abs.starts_with(&game_abs), "choose an output directory outside the game installation");
    let pool = rayon::ThreadPoolBuilder::new().num_threads(options.threads.unwrap_or(0)).build()?;
    let mut report = json!({
        "format": "OpenRAGE batch export v1",
        "game": game.display().to_string(),
        "output": out.display().to_string(),
        "limit_per_category": options.limit,
        "warning": "Unsupported and unreadable assets remain unexported; see manifests"
    });
    ensure!(!options.world_only || !options.skip_models || options.skip_textures, "world-only texture export requires the model stage to collect dependencies");
    let refs = if options.world_only && !options.skip_models {
        progress("Scanning world placement and dictionary references...".into());
        Some(pool.install(|| super::world::export_references(game, cancel, &std::sync::Mutex::new(&mut *progress)))?)
    } else { None };
    let mut texture_keys = HashSet::new();
    report["world_only"] = json!(options.world_only);
    if !options.skip_models && !cancel.load(Ordering::Relaxed) {
        progress("Exporting models to GLB...".into());
        report["models"] = pool.install(|| export_models(game, out, options, refs.as_ref(), &mut texture_keys, cancel, progress))?;
    }
    if !options.skip_textures && !cancel.load(Ordering::Relaxed) {
        progress("Exporting textures to DDS...".into());
        report["textures"] = export_textures(game, out, options, options.world_only.then_some(&texture_keys), cancel, progress)?;
    }
    if !options.skip_world && !cancel.load(Ordering::Relaxed) {
        progress("Exporting world placements to JSON...".into());
        report["world"] = pool.install(|| super::world::export_json_controlled(game, &out.join("world"), options.limit, options.overwrite, cancel, &std::sync::Mutex::new(&mut *progress)))?;
    }
    report["cancelled"] = json!(cancel.load(Ordering::Relaxed));
    json_file(&out.join("manifests").join("summary.json"), &report)?;
    eprintln!("Export complete: {}", out.join("manifests/summary.json").display());
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_ids_are_stable_and_path_sensitive() {
        let a = "packs.rpf/a.rpf/building.#dr";
        let b = "packs.rpf/b.rpf/building.#dr";
        assert_eq!(source_id(a), source_id(a));
        assert_ne!(source_id(a), source_id(b));
        assert_eq!(source_id(a).len(), 24);
    }

    #[test]
    fn model_hash_supports_named_and_hashed_archetypes() {
        assert_eq!(archetype_hash("building"), rage_core::hash::joaat("building"));
        assert_eq!(archetype_hash("hash_1234abcd"), 0x1234_abcd);
    }
}
