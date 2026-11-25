//! CLI-Einstieg des Trainingsgeruests.
//!
//! Subkommandos und Rueckgabewerte sind so gewaehlt, dass der Container-Healthcheck
//! und ein RunPod-Soforttest denselben Aufruf benutzen koennen:
//! `shiro smoke` tut alles und endet mit Code 0 nur bei Erfolg.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use shiro::cli::{self, Command};
use shiro::config::{ModelConfig, TrainConfig};
use shiro::data::algebra;
use shiro::data::format;
use shiro::data::formatgen;
use shiro::data::formel;
use shiro::data::games;
use shiro::data::generate;
use shiro::data::loader::Dataset;
use shiro::data::logic;
use shiro::data::kontext;
use shiro::data::manifest::{Manifest, ShardEntry, checksum_hex};
use shiro::data::preflight;
use shiro::data::quant;
use shiro::data::rechnen;
use shiro::data::semantics;
use shiro::data::seq;
use shiro::data::geschlossen;
use shiro::data::sprachlogik;
use shiro::data::sprachmix;
use shiro::data::backup;
use shiro::data::curriculum;
use shiro::data::vielfaltmessung;
use shiro::data::bruch;
use shiro::data::detektiv;
use shiro::data::einheit;
use shiro::data::vielfalt;
use shiro::data::prozent;
use shiro::data::zahl;
use shiro::data::folge;
use shiro::data::geometrie;
use shiro::data::gleichung;
use shiro::data::potenzen;
use shiro::data::regel;
use shiro::error::Result;
use shiro::model::tiny::TinyModel;
use shiro::train::checkpoint_verify;
use shiro::train::trainer;

fn main() -> ExitCode {
    match real_main() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // Fehlerkette vollstaendig ausgeben: im Pod ist das Log die einzige Spur.
            eprintln!("FEHLER: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn real_main() -> Result<()> {
    let args = cli::parse(std::env::args().skip(1))?;
    // **Geraetewahl einmal fuer den ganzen Prozess** (O-T8): das Flag gewinnt
    // gegen `SHIRO_BACKEND`, sonst gilt `auto` (GPU wenn benutzbar, sonst CPU).
    // Danach liest jeder rechnende Pfad dieselbe Wahl - ein Backendwechsel
    // mitten im Lauf waere mit bitgenauem Resume (D-023) unvereinbar.
    shiro::backend::setze_wahl(shiro::backend::aus_umgebung_und_flag(args.backend)?);
    match args.command.clone() {
        Command::Help => {
            print!("{}", cli::HELP);
            Ok(())
        }
        Command::Version => {
            println!("shiro {}", shiro::VERSION);
            Ok(())
        }
        Command::Info => cmd_info(&args),
        Command::GenSample { records, out_dir } => cmd_gen_sample(records, &out_dir),
        Command::GenerateLogic { opts } => cmd_generate_logic(&opts),
        Command::ImportText { opts } => cmd_import_text(&opts),
        Command::Mix { text, aufgaben, out, wiederholungen } => {
            cmd_mix(text.as_path(), aufgaben.as_path(), out.as_path(), wiederholungen)
        }
        Command::GenerateSemantics { opts } => cmd_generate_semantics(&opts),
        Command::GenerateGames { opts } => cmd_generate_games(&opts),
        Command::GenerateFormat { opts } => cmd_generate_format(&opts),
        Command::GenerateQuant { opts } => cmd_generate_quant(&opts),
        Command::Combine {
            sources,
            out_dir,
            antwortform,
        } => cmd_data_combine(&sources, &out_dir, antwortform),
        Command::GenerateSeq { opts } => cmd_generate_seq(&opts),
        Command::GenerateGeschlossen { opts } => cmd_generate_geschlossen(&opts),
        Command::GenerateSprachlogik { opts } => cmd_generate_sprachlogik(&opts),
        Command::VielfaltMessen { dir } => cmd_vielfalt_messen(dir.as_path()),
        Command::Curriculum { dir } => cmd_curriculum(dir.as_path()),
        Command::Backup { quelle, ziel } => cmd_backup(quelle.as_path(), ziel.as_path()),
        Command::SprachMix { quelle, ziel, en_jeder } => {
            cmd_sprachmix(quelle.as_path(), ziel.as_path(), en_jeder)
        }
        Command::GenerateKontext { opts } => cmd_generate_kontext(&opts),
        Command::Preflight {
            dir,
            manifest,
            max_fremd,
        } => cmd_preflight(&dir, &manifest, max_fremd),
        Command::GenerateAlgebra { opts } => cmd_generate_algebra(&opts),
        Command::GenerateZahl { opts } => cmd_generate_zahl(&opts),
        Command::GenerateRechnen { opts } => cmd_generate_rechnen(&opts),
        Command::GenerateDetektiv { opts } => cmd_generate_detektiv(&opts),
        Command::GenerateBruch { opts } => cmd_generate_bruch(&opts),
        Command::GenerateProzent { opts } => cmd_generate_prozent(&opts),
        Command::GenerateEinheit { opts } => cmd_generate_einheit(&opts),
        Command::GenerateVielfalt { opts } => cmd_generate_vielfalt(&opts),
        Command::GenerateRegel { opts } => cmd_generate_regel(&opts),
        Command::GenerateGleichung { opts } => cmd_generate_gleichung(&opts),
        Command::GeneratePotenzen { opts } => cmd_generate_potenzen(&opts),
        Command::GenerateGeometrie { opts } => cmd_generate_geometrie(&opts),
        Command::GenerateFolge { opts } => cmd_generate_folge(&opts),
        Command::GenerateFormel { opts } => cmd_generate_formel(&opts),
        Command::Agent {
            capability,
            parent,
            weights,
            iterations,
            eval_records,
            train_steps,
            pack,
            replay_share,
            lr,
            seed,
            ohne_hebel,
            formreplay,
            dry_run,
        } => cmd_agent(
            &capability,
            parent,
            weights,
            iterations,
            eval_records,
            train_steps,
            pack,
            replay_share,
            lr,
            seed,
            ohne_hebel,
            formreplay,
            dry_run,
        ),
        Command::ValidateData => cmd_validate_data(&args),
        Command::VerifyCheckpoint { path } => cmd_verify_checkpoint(path),
        Command::Export { out } => cmd_export(&args, out),
        Command::Hub { action } => cmd_hub(action),
        Command::Chat {
            prompt,
            max_new,
            temperature,
            top_k,
        } => cmd_chat(&args, &prompt, max_new, temperature, top_k),
        Command::Eval => cmd_eval(&args),
        Command::Smoke => cmd_train(&args, false),
        Command::Train => cmd_train(&args, true),
    }
}

/// Trainingslauf samt Gegenprobe der Modellstaende.
///
/// `real = false` ist der **Platzhalter-Pfad** (`smoke`): schnell,
/// deterministisch, schreibt `.bckpt` (nur Ausgabekopf) und wird bitgleich gegen
/// den Digest geprueft. Diese Ausgabe ist die Pipeline-Gegenprobe und bleibt
/// inhaltlich unveraendert.
///
/// `real = true` ist der **echte Burn-Lauf** (`train`): alle Gewichte werden
/// aktualisiert und als vollstaendige `.safetensors`-Modellstaende geschrieben.
/// Dort stehen zusaetzlich das Backend, jeder Modellstand mit Byte-Groesse und
/// der gemessene Durchsatz; die `.bckpt`-Gegenprobe entfaellt, weil dieses
/// Format hier gar nicht entsteht.
fn cmd_train(args: &cli::Args, real: bool) -> Result<()> {
    let cfg = cli::resolve_config(args)?;
    println!("Konfiguration : {}", args.config.display());
    println!(
        "Modell        : d_model={} layers={} heads={} -> {} Parameter",
        cfg.model.d_model,
        cfg.model.n_layers,
        cfg.model.n_heads,
        cfg.model.param_count()
    );
    println!("Daten         : {}", cfg.data.dir.display());
    println!(
        "Lauf          : {} Schritte, Batch {} x {} Bytes, Seed {}",
        cfg.run.steps, cfg.data.batch_size, cfg.data.seq_len, cfg.run.seed
    );

    if real {
        println!("Backend       : {}", shiro::backend::beschreibung()?);
    }
    if let Some(p) = &args.resume {
        println!("Fortsetzen    : {}", p.display());
    }

    let report = if real {
        trainer::run_real(
            &cfg,
            &args.config.display().to_string(),
            args.resume.as_deref(),
        )?
    } else {
        if args.resume.is_some() {
            shiro::error::bail!(
                "--resume gibt es nur im echten Pfad: der Platzhalterlauf kennt nur den Ausgabekopf"
            );
        }
        trainer::run(&cfg, &args.config.display().to_string())?
    };

    println!("\n--- Ergebnis ---");
    println!("Shards        : {}", report.shards);
    println!("Datensaetze   : {}", report.records);
    println!("Nutzbytes     : {}", report.payload_bytes);
    println!("Parameter     : {}", report.params);
    println!(
        "Loss          : {:.4} -> {:.4} (beste {:.4})",
        report.first_loss, report.last_loss, report.best_loss
    );
    println!(
        "Perplexitaet  : {:.1} -> {:.1}",
        report.first_loss.exp(),
        report.last_loss.exp()
    );
    println!("Dauer         : {:.3} s", report.total_seconds);
    println!("Zielbytes     : {}", report.total_bytes);
    println!("Log           : {}", report.log_path.display());

    // Gegenprobe im Platzhalter-Pfad: .bckpt muss bitgleich wiederherstellbar sein.
    for path in &report.checkpoints {
        let v = checkpoint_verify::verify_file(path)?;
        println!(
            "Checkpoint    : {} (Schritt {}, {} Parameter, {} Bytes, Digest {:016x}) OK",
            v.path, v.step, v.params, v.bytes, v.digest
        );
    }
    if !real && report.checkpoints.is_empty() {
        println!("Checkpoint    : keiner geschrieben (checkpoint_every = 0)");
    }

    // Echter Pfad: vollstaendige Modellstaende + gemessener Durchsatz.
    for path in &report.exports {
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        println!("Modellstand   : {} ({} Bytes)", path.display(), size);
    }
    if real && report.exports.is_empty() {
        println!("Modellstand   : keiner geschrieben (checkpoint_every = 0)");
    }

    // B6: fortsetzbare Staende (Gewichte + AdamW-Zustand + Schrittnummer).
    for path in &report.states {
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        println!("Fortsetzbar   : {} ({} Bytes)", path.display(), size);
    }
    if let Some(last) = report.states.last() {
        println!(
            "Weiter mit    : shiro train --config {} --resume {}",
            args.config.display(),
            last.display()
        );
    }
    if real {
        let gflops =
            trainer::effective_gflops(report.params, report.total_bytes, report.total_seconds);
        let bytes_per_s = report.total_bytes as f64 / report.total_seconds.max(1e-9);
        println!("Bytes/s       : {:.0}", bytes_per_s);
        println!("Effektiv      : {:.2} GFLOPS (6*N*D, gemessen)", gflops);
    }

    if !report.last_loss.is_finite() {
        shiro::error::bail!("Lauf ohne gueltigen Loss beendet");
    }
    Ok(())
}

fn cmd_info(args: &cli::Args) -> Result<()> {
    let cfg = cli::resolve_config(args)?;
    println!("shiro {}", shiro::VERSION);
    println!("Konfiguration : {}", args.config.display());
    println!("Lauf          : {}", cfg.run.name);
    println!("Seed          : {}", cfg.run.seed);
    println!("Schritte      : {}", cfg.run.steps);
    println!("Datenordner   : {}", cfg.data.dir.display());
    println!("Checkpoints   : {}", cfg.run.output_dir.display());
    println!("Logs          : {}", cfg.run.log_dir.display());
    println!("Batch         : {}", cfg.data.batch_size);
    println!("Sequenzlaenge : {}", cfg.data.seq_len);
    println!(
        "Praezision    : Gewichte {}, Autocast {}",
        cfg.precision.weights, cfg.precision.autocast
    );
    println!(
        "Modell        : d_model={} layers={} heads={} d_ff={} vocab={} ctx={}",
        cfg.model.d_model,
        cfg.model.n_layers,
        cfg.model.n_heads,
        cfg.model.d_ff,
        cfg.model.vocab_size,
        cfg.model.max_seq_len
    );
    println!("Parameter     : {}", cfg.model.param_count());
    // Speicherrechnung aus byte-model-gpu-analyse.md Abschnitt 3.1.
    let p = cfg.model.param_count() as f64;
    println!(
        "Trainingsspeicher (Schaetzung): Gewichte {:.1} MB, Gradienten {:.1} MB, AdamW {:.1} MB",
        p * 4.0 / 1e6,
        p * 2.0 / 1e6,
        p * 8.0 / 1e6
    );
    println!("Inferenz (FP16)               : {:.1} MB", p * 2.0 / 1e6);
    Ok(())
}

/// Schreibt einen Shard und gibt den passenden Manifest-Eintrag zurueck.
///
/// Der Eintrag wird **aus der geschriebenen Datei** gebildet, nicht aus den
/// Eingabedaten: nur so koennen Manifest und Datei nicht auseinanderlaufen.
/// Genau diese Kopplung prueft `Dataset::load` bzw. `Dataset::verify`.
///
/// **Hier liegt die Orthographie-Umstellung.** Jeder Generator schreibt ueber diese
/// Funktion; statt 78 Zeichenketten in zehn Dateien einzeln anzufassen, wird jeder
/// Datensatz beim Schreiben an seinen Marken zerlegt und in echte deutsche Schreibweise
/// gebracht (`orthographie::record_nach_umlaut`). Die Tabelle in `orthographie.rs` ist
/// damit die einzige Quelle der Zuordnung, und kein Generator kann sie vergessen.
fn write_shard_with_entry(path: &Path, records: &[Vec<u8>], note: &str) -> Result<ShardEntry> {
    let umgestellt: Vec<Vec<u8>> = records
        .iter()
        .map(|r| shiro::data::orthographie::record_nach_umlaut(r))
        .collect();
    let records = &umgestellt[..];
    let file_size = format::write_shard(path, records, note)?;
    let raw = std::fs::read(path)?;
    let shard = format::read_shard(path)?;
    Ok(ShardEntry {
        id: 0,
        path: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "shard-0000.bin".to_string()),
        records: shard.records.len() as u64,
        payload_bytes: shard.payload_bytes(),
        file_size,
        checksum: checksum_hex(&raw),
    })
}

/// Erzeugt Beispieldaten und ein Manifest (e4).
fn cmd_gen_sample(records: usize, out_dir: &Path) -> Result<()> {
    let seed = 1337u64;
    let recs = generate::generate_records(records, seed)?;
    let shard_path = out_dir.join("shard-0000.bin");
    let mut entry = write_shard_with_entry(&shard_path, &recs, "sample")?;
    entry.id = 0;

    let mut manifest = Manifest::new(
        seed,
        "Beispieldaten Stufe 1 (Logik) und Stufe 2 (Mathematik)",
    );
    manifest
        .tasks
        .insert("logic".into(), records.div_ceil(2) as u64);
    manifest.tasks.insert("math".into(), (records / 2) as u64);
    let file_size = entry.file_size;
    let payload_bytes = entry.payload_bytes;
    manifest.shards.push(entry);
    let manifest_path = out_dir.join("manifest.json");
    manifest.save(&manifest_path)?;

    println!(
        "Shard        : {} ({} Bytes)",
        shard_path.display(),
        file_size
    );
    println!("Manifest     : {}", manifest_path.display());
    println!("Datensaetze  : {}", records);
    println!("Nutzbytes    : {payload_bytes}");
    println!("\nBeispiel:");
    let shard = format::read_shard(&shard_path)?;
    if let Some(first) = shard.records.first() {
        println!("  {}", shiro::data::bytes::to_display(first));
    }
    Ok(())
}

/// Importiert beliebigen Text als Korpus (Sprachschicht).
///
/// Gegenstueck zu den Aufgabengeneratoren: hier entsteht kein Aufgabenformat,
/// sondern Stuecke echten Textes (Wikipedia, Buecher, Dokumentation). Der
/// Importer zerlegt ihn und schreibt Shards plus Manifest - mehr nicht.
fn cmd_import_text(opts: &shiro::data::textimport::Options) -> Result<()> {
    let r = shiro::data::textimport::import(opts)?;
    println!("Dateien       : {}", r.files);
    println!("Datensaetze   : {}", r.records);
    println!(
        "Nutzbytes     : {} ({:.1} MiB)",
        r.payload_bytes,
        r.payload_bytes as f64 / (1024.0 * 1024.0)
    );
    println!("Shards        : {}", r.shards);
    println!("Kuerzester    : {} B", r.shortest);
    println!("Laengster     : {} B", r.longest);
    if r.skipped_files > 0 {
        println!("Uebersprungen : {} (Binaerdateien oder nicht lesbar)", r.skipped_files);
    }
    println!("Ziel          : {}", opts.out.display());
    Ok(())
}

/// **Text und Aufgaben verschraenken** (Runde 470).
///
/// Der Loader liest sequenziell. Laegen die Aufgaben gesammelt am Ende, saehe das
/// Modell sie einmal am Schluss und danach nie wieder - bei 10 GB Text waeren sie
/// nach 1,5 % des Trainings vergessen. `wiederholungen` bestimmt, wie oft sie
/// zwischen den Text treten.
fn cmd_mix(
    text: &std::path::Path,
    aufgaben: &std::path::Path,
    out: &std::path::Path,
    wiederholungen: usize,
) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let r = shiro::data::mix::verschraenken(text, aufgaben, out, wiederholungen)?;

    println!("Text          : {}", text.display());
    println!("Aufgaben      : {}", aufgaben.display());
    println!("Wiederholungen: {wiederholungen}");
    println!("Shards        : {}", r.shards);
    println!("Datensaetze   : {}", r.records);
    println!("davon Aufgaben: {}", r.aufgaben);
    println!("Ziel          : {}", out.display());

    // Manifest, damit `validate-data` und der Loader den Ordner pruefen koennen.
    let mut m = Manifest::new(471, format!("gemischt: {} Datensaetze", r.records));
    for i in 0..r.shards {
        let name = format!("shard-{i:04}.bin");
        let pfad = out.join(&name);
        let raw = std::fs::read(&pfad)?;
        let s = shiro::data::format::read_shard(&pfad)?;
        m.shards.push(shiro::data::manifest::ShardEntry {
            id: i as u32,
            path: name,
            records: s.records.len() as u64,
            payload_bytes: s.payload_bytes(),
            file_size: raw.len() as u64,
            checksum: shiro::data::manifest::checksum_hex(&raw),
        });
    }
    m.save(out.join("manifest.json"))?;
    println!("Manifest      : {}", out.join("manifest.json").display());
    Ok(())
}

/// Erzeugt den Korpus "Logik und analytisches Denken" (Stufe 1).
///
/// Ergebnis sind zwei Ordner: `<out>/train/` und `<out>/val/`. Getrennte Ordner
/// statt zwei Shards in einem Ordner, weil das Manifest die Training/Held-out-
/// Grenze zieht - ein einzelnes Manifest mit beiden Mengen koennte vom Loader
/// nicht getrennt werden.
fn cmd_generate_logic(opts: &cli::LogicGenOptions) -> Result<()> {
    let gen_opts = logic::Options {
        train_records: opts.records,
        val_percent: opts.val_percent,
        seed: opts.seed,
        category: opts.category,
        level: opts.level,
        min_chain: opts.min_chain,
        max_digits: opts.max_digits,
    };
    let data = logic::generate(&gen_opts)?;

    println!("Korpus       : Logik und analytisches Denken (Stufe 1)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    if let Some(c) = opts.category {
        println!("Kategorie    : {}", c.short());
    }
    if let Some(l) = opts.level {
        println!("Stufe        : {}", l.key());
    }
    if let Some(m) = opts.min_chain {
        println!("Mindestkette : {m} (Extrapolationstest)");
    }

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let note = |what: &str| -> String {
        // Die Notiz im Shard-Header hat genau 8 ASCII-Zeichen Platz.
        let mut s = what.to_string();
        s.truncate(8);
        s
    };

    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry = write_shard_with_entry(
        &train_dir.join("shard-0000.bin"),
        &train_records,
        &note("logic-tr"),
    )?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Logik und analytisches Denken, Stufe 1 - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    fill_logic_tasks(&mut train_manifest, &data.train_stats);
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    if !val_records.is_empty() {
        let val_entry = write_shard_with_entry(
            &val_dir.join("shard-0000.bin"),
            &val_records,
            &note("logic-va"),
        )?;
        let mut val_manifest = Manifest::new(
            opts.seed,
            format!(
                "Logik und analytisches Denken, Stufe 1 - Held-out ({} Datensaetze)",
                val_records.len()
            ),
        );
        fill_logic_tasks(&mut val_manifest, &data.val_stats);
        val_manifest.shards.push(val_entry);
        val_manifest.save(val_dir.join("manifest.json"))?;
    }

    report_logic(&data);

    println!("\nAusgabe:");
    println!("  Training   : {}", train_dir.display());
    println!("  Held-out   : {}", val_dir.display());
    println!(
        "  Laengster Datensatz: {} Bytes (seq_len muss mindestens so gross sein)",
        data.max_record_len()
    );
    println!(
        "\nHinweis: `shiro validate-data --config configs/train.logic.toml` prueft beide Stufen."
    );
    Ok(())
}

/// Schreibt eine JSONL-Begleitdatei zum Korpus - die **lesbare** Ansicht.
///
/// Konvention wie bei `data/add/jsonl`: eine Zeile je Datensatz, die
/// Strukturmarken als Latin-1-Zeichen (`0xFE` -> `\u00fe`), damit die Datei
/// verlustfrei und ohne Binaeranteil lesbar bleibt. Die JSONL-Datei ist
/// **Begleitung**, nicht Trainingsdaten - der Loader liest nur die Shards.
fn write_semantics_jsonl(path: &std::path::Path, records: &[semantics::GenRecord]) -> Result<()> {
    use std::io::Write;

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::fs::File::create(path)?;
    let mut w = std::io::BufWriter::new(file);
    for (i, r) in records.iter().enumerate() {
        let text: String = r.record.iter().map(|b| char::from(*b)).collect();
        let line = serde_json::json!({
            "id": format!("sem-{:05}", i),
            "typ": r.category.short(),
            "bewegung": r.category.movement(),
            "stufe": r.level.key(),
            "antwort": r.answer,
            "text": text,
        });
        writeln!(w, "{line}")?;
    }
    w.flush()?;
    Ok(())
}

/// Erzeugt den Korpus "Programm-Semantik und Fehlerort" (Familie 1, **D-024**).
///
/// Der Verifier dieses Korpus ist der **Interpreter in `src/data/semantics.rs`**:
/// die Antwort jedes Datensatzes stammt aus einem Lauf der Mini-VM, nie aus einer
/// Formel des Generators. Der Bericht nennt deshalb die **Shortcut-Baseline** je
/// Aufgabentyp - ohne sie ist ein Korpus nicht bewertbar.
fn cmd_generate_semantics(opts: &cli::SemanticsGenOptions) -> Result<()> {
    let gen_opts = semantics::Options {
        train_records: opts.records,
        val_percent: opts.val_percent,
        seed: opts.seed,
        category: None,
        level: None,
    };
    let data = semantics::generate(&gen_opts)?;

    println!("Korpus       : Programm-Semantik und Fehlerort (Mini-VM v1, Familie 1)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let note = |what: &str| -> String {
        let mut s = what.to_string();
        s.truncate(8);
        s
    };

    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry = write_shard_with_entry(
        &train_dir.join("shard-0000.bin"),
        &train_records,
        &note("sem-tr"),
    )?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Programm-Semantik und Fehlerort (Mini-VM v1) - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    fill_semantics_tasks(&mut train_manifest, &data.train_stats);
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    if !val_records.is_empty() {
        let val_entry = write_shard_with_entry(
            &val_dir.join("shard-0000.bin"),
            &val_records,
            &note("sem-val"),
        )?;
        let mut val_manifest = Manifest::new(
            opts.seed,
            format!(
                "Programm-Semantik und Fehlerort (Mini-VM v1) - Held-out ({} Datensaetze)",
                val_records.len()
            ),
        );
        fill_semantics_tasks(&mut val_manifest, &data.val_stats);
        val_manifest.shards.push(val_entry);
        val_manifest.save(val_dir.join("manifest.json"))?;
    }

    write_semantics_jsonl(&opts.out_dir.join("jsonl/train.jsonl"), &data.train)?;
    if !data.val.is_empty() {
        write_semantics_jsonl(&opts.out_dir.join("jsonl/val.jsonl"), &data.val)?;
    }

    report_semantics(&data);
    println!("Trainingsordner: {}", train_dir.display());
    println!("JSONL (lesbar) : {}", opts.out_dir.join("jsonl").display());
    if !val_records.is_empty() {
        println!("Held-out       : {}", val_dir.display());
    }
    Ok(())
}

/// Bericht je Aufgabentyp - Pflicht, weil ein Generator sonst unbemerkt
/// einseitig werden kann: **die Shortcut-Baseline ist der ehrliche Wert**.
/// Schreibt die JSONL-Begleitdatei zum Spiele-Korpus - die **lesbare** Ansicht.
///
/// Konvention wie bei den anderen Korpora: eine Zeile je Datensatz, die
/// Strukturmarken als Latin-1-Zeichen (`0xFE` -> `\u00fe`), damit die Datei
/// verlustfrei und ohne Binaeranteil lesbar bleibt. Der Loader liest nur die
/// Shards; die JSONL-Datei ist Begleitung.
fn write_games_jsonl(path: &std::path::Path, records: &[games::GenRecord]) -> Result<()> {
    use std::io::Write;

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::fs::File::create(path)?;
    let mut w = std::io::BufWriter::new(file);
    for (i, r) in records.iter().enumerate() {
        let text: String = r.record.iter().map(|b| char::from(*b)).collect();
        let line = serde_json::json!({
            "id": format!("gm-{:06}", i),
            "spielart": r.kind.key(),
            "typ": r.category.key(),
            "stufe": r.level.key(),
            "schritte": r.steps,
            "antwort": r.answer,
            "text": text,
        });
        writeln!(w, "{line}")?;
    }
    w.flush()?;
    Ok(())
}

/// Erzeugt den Korpus "Spiele und Raetsel" (alle Spiel-Umgebungen).
///
/// Der Verifier ist **je Spielart ein eigener Solver** in `src/data/games.rs`:
/// die Antwort jedes Datensatzes stammt aus einer Suche, nie aus einer Formel des
/// Generators. Der Bericht nennt deshalb die **Shortcut-Baseline** je Spielart und
/// Aufgabentyp - ohne sie ist ein Korpus nicht bewertbar.
fn cmd_generate_games(opts: &cli::GamesGenOptions) -> Result<()> {
    let kind = match &opts.kind {
        Some(k) => Some(
            games::Kind::parse(k)
                .ok_or_else(|| shiro::error::anyhow!("--kind: unbekannte Spielart `{k}`"))?,
        ),
        None => None,
    };
    let category = match &opts.category {
        Some(c) => Some(match c.as_str() {
            "solve" => games::Category::Solve,
            "legal" => games::Category::Legal,
            "bug" => games::Category::Bug,
            "repair" => games::Category::Repair,
            other => shiro::error::bail!("--category: unbekannter Aufgabentyp `{other}`"),
        }),
        None => None,
    };
    let gen_opts = games::Options {
        train_records: opts.records,
        val_percent: opts.val_percent,
        seed: opts.seed,
        kind,
        category,
    };
    let data = games::generate(&gen_opts)?;

    println!("Korpus       : Spiele und Raetsel (alle Spiel-Umgebungen)");
    if let Some(k) = kind {
        println!("Spielart     : {}", k.key());
    }
    if let Some(c) = category {
        println!("Aufgabentyp  : {}", c.key());
    }
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry =
        write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "gm-tr")?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Spiele und Raetsel - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    fill_games_tasks(&mut train_manifest, &data.train_stats);
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    if !val_records.is_empty() {
        let val_entry =
            write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "gm-val")?;
        let mut val_manifest = Manifest::new(
            opts.seed,
            format!(
                "Spiele und Raetsel - Held-out ({} Datensaetze)",
                val_records.len()
            ),
        );
        fill_games_tasks(&mut val_manifest, &data.val_stats);
        val_manifest.shards.push(val_entry);
        val_manifest.save(val_dir.join("manifest.json"))?;
    }

    write_games_jsonl(&opts.out_dir.join("jsonl/train.jsonl"), &data.train)?;
    if !data.val.is_empty() {
        write_games_jsonl(&opts.out_dir.join("jsonl/val.jsonl"), &data.val)?;
    }

    report_games(&data);
    println!("Trainingsordner: {}", train_dir.display());
    if !val_records.is_empty() {
        println!("Held-out       : {}", val_dir.display());
    }
    Ok(())
}

/// Bericht je Spielart und Aufgabentyp - mit Shortcut-Baseline.
fn report_games(data: &games::Generated) {
    println!("\n--- Aufgaben je Spielart und Typ ---");
    println!(
        "{:<16} {:<8} {:>7} {:>6} {:>6} {:>6} {:>9} {:>8} {:>9}",
        "Spielart", "Typ", "n", "easy", "med", "hart", "Laenge", "Schritte", "Raten %"
    );
    for kind in games::Kind::ALL {
        for cat in games::Category::ALL {
            if let Some(st) = data.train_stats.get(&(kind, cat)) {
                let (_, pct) = st.shortcut_baseline();
                println!(
                    "{:<16} {:<8} {:>7} {:>6} {:>6} {:>6} {:>4}-{:<4} {:>8.1} {:>9.1}",
                    kind.key(),
                    cat.key().trim_start_matches("game."),
                    st.total,
                    st.easy,
                    st.medium,
                    st.hard,
                    st.min_len,
                    st.max_len,
                    st.mean_steps(),
                    pct
                );
            }
        }
    }
    println!(
        "\nNutzlast Training: {} B, Held-out: {} B, laengster Datensatz: {} B (Grenze 4096)",
        data.total_train_payload(),
        data.total_val_payload(),
        data.max_record_len()
    );
    println!(
        "Versuche: {} (verworfen {}, Dubletten {}) / Held-out: {} (verworfen {}, Dubletten {})",
        data.train_report.attempts,
        data.train_report.rejected,
        data.train_report.duplicates,
        data.val_report.attempts,
        data.val_report.rejected,
        data.val_report.duplicates
    );
    println!(
        "Grenze: kein Datensatz ueber RECORD_MAX 3500 -> {}",
        if data.max_record_len() <= 3500 {
            "eingehalten"
        } else {
            "VERLETZT"
        }
    );
}

/// Traegt Spielart und Aufgabentyp ins Manifest ein.
fn fill_games_tasks(
    manifest: &mut Manifest,
    stats: &std::collections::BTreeMap<(games::Kind, games::Category), games::TaskStat>,
) {
    for ((kind, cat), st) in stats {
        // Zwei Schluessel je Zelle: Spielart und Aufgabentyp - damit ist im
        // Manifest sichtbar, welche Umgebung wie oft vorkommt.
        manifest
            .tasks
            .insert(format!("{}.{}", kind.key(), cat.key()), st.total);
        for level in games::Level::ALL {
            let n = match level {
                games::Level::Easy => st.easy,
                games::Level::Medium => st.medium,
                games::Level::Hard => st.hard,
            };
            if n > 0 {
                manifest.tasks.insert(
                    format!("level.{}.{}.{}", kind.key(), cat.key(), level.key()),
                    n,
                );
            }
        }
    }
}
fn report_semantics(data: &semantics::Generated) {
    println!("\n--- Aufgaben je Familie ---");
    println!(
        "{:<9} {:>7} {:>7} {:>7} {:>8} {:>9} {:>10} {:>11}",
        "Typ", "n", "easy", "medium", "hart", "Laenge", "Schritte", "Raten %"
    );
    for cat in semantics::Category::ALL {
        if let Some(st) = data.train_stats.get(&cat) {
            let (_, pct) = st.shortcut_baseline();
            println!(
                "{:<9} {:>7} {:>7} {:>7} {:>8} {:>9} {:>10.1} {:>11.1}",
                cat.short(),
                st.total,
                st.easy,
                st.medium,
                st.hard,
                format!("{}..{}", st.min_len, st.max_len),
                st.mean_steps(),
                pct
            );
        }
    }
    println!(
        "Nutzbytes    : {} (Training) + {} (Held-out)",
        data.total_train_payload(),
        data.total_val_payload()
    );
    println!(
        "Laengster    : {} B (Grenze MAX_RECORD_LEN 4096)",
        data.max_record_len()
    );
    println!(
        "Dubletten    : {} von {} Versuchen (Training)",
        data.train_report.duplicates, data.train_report.attempts
    );
}

/// Fuellt `tasks` eines Manifests aus der Statistik des Semantikkorpus.
fn fill_semantics_tasks(
    manifest: &mut Manifest,
    stats: &std::collections::BTreeMap<semantics::Category, semantics::TaskStat>,
) {
    for (cat, st) in stats {
        manifest.tasks.insert(cat.key().into(), st.total);
        for level in semantics::Level::ALL {
            let n = match level {
                semantics::Level::Easy => st.easy,
                semantics::Level::Medium => st.medium,
                semantics::Level::Hard => st.hard,
            };
            if n > 0 {
                manifest
                    .tasks
                    .insert(format!("level.{}.{}", cat.short(), level.key()), n);
            }
        }
        if st.fehler > 0 {
            manifest
                .tasks
                .insert(format!("answer.{}.fehler", cat.short()), st.fehler);
        }
    }
}

/// Schreibt eine JSONL-Begleitdatei zum Format-Korpus - die **lesbare** Ansicht.
///
/// Konvention wie bei `data/add/jsonl` und beim Semantikkorpus: eine Zeile je
/// Datensatz, die Strukturmarken als Latin-1-Zeichen (`0xFE` -> `\u00fe`), damit
/// die Datei verlustfrei und ohne Binaeranteil lesbar bleibt. Der Loader liest nur
/// die Shards - die JSONL-Datei ist Begleitung.
fn write_format_jsonl(path: &std::path::Path, records: &[formatgen::GenRecord]) -> Result<()> {
    use std::io::Write;

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::fs::File::create(path)?;
    let mut w = std::io::BufWriter::new(file);
    for (i, r) in records.iter().enumerate() {
        let text: String = r.record.iter().map(|b| char::from(*b)).collect();
        let line = serde_json::json!({
            "id": format!("fmt-{:05}", i),
            "typ": r.category.short(),
            "bewegung": r.category.movement(),
            "stufe": r.level.key(),
            "antwort": r.answer,
            "text": text,
        });
        writeln!(w, "{line}")?;
    }
    w.flush()?;
    Ok(())
}

/// Erzeugt den Korpus "Format-Erkennung aus Bytes" (Familie 2, **D-021**).
///
/// Der Verifier ist der **Detektor** in `src/data/formats.rs`: jede Antwort stammt
/// aus Signaturvergleich, Gueltigkeitsprobe oder Strukturparser, nie aus einer
/// Formel des Generators. Der Bericht nennt deshalb die **Shortcut-Baseline** je
/// Aufgabentyp - ohne sie ist ein Korpus nicht bewertbar.
fn cmd_generate_format(opts: &cli::FormatGenOptions) -> Result<()> {
    let gen_opts = formatgen::Options {
        train_records: opts.records,
        val_percent: opts.val_percent,
        seed: opts.seed,
        category: None,
        level: None,
    };
    let data = formatgen::generate(&gen_opts)?;

    println!("Korpus       : Format-Erkennung aus Bytes (Familie 2, D-021)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let note = |what: &str| -> String {
        // Die Notiz im Shard-Header hat genau 8 ASCII-Zeichen Platz.
        let mut s = what.to_string();
        s.truncate(8);
        s
    };

    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry = write_shard_with_entry(
        &train_dir.join("shard-0000.bin"),
        &train_records,
        &note("fmt-tr"),
    )?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Format-Erkennung aus Bytes (Familie 2) - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    fill_format_tasks(&mut train_manifest, &data.train_stats);
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    if !val_records.is_empty() {
        let val_entry = write_shard_with_entry(
            &val_dir.join("shard-0000.bin"),
            &val_records,
            &note("fmt-val"),
        )?;
        let mut val_manifest = Manifest::new(
            opts.seed,
            format!(
                "Format-Erkennung aus Bytes (Familie 2) - Held-out ({} Datensaetze)",
                val_records.len()
            ),
        );
        fill_format_tasks(&mut val_manifest, &data.val_stats);
        val_manifest.shards.push(val_entry);
        val_manifest.save(val_dir.join("manifest.json"))?;
    }

    write_format_jsonl(&opts.out_dir.join("jsonl/train.jsonl"), &data.train)?;
    if !data.val.is_empty() {
        write_format_jsonl(&opts.out_dir.join("jsonl/val.jsonl"), &data.val)?;
    }

    report_format(&data);
    println!("Trainingsordner: {}", train_dir.display());
    println!("JSONL (lesbar) : {}", opts.out_dir.join("jsonl").display());
    if !val_records.is_empty() {
        println!("Held-out       : {}", val_dir.display());
    }
    Ok(())
}

/// Bericht je Aufgabentyp samt Shortcut-Baseline.
fn report_format(data: &formatgen::Generated) {
    println!("\n--- Aufgaben je Familie ---");
    println!(
        "{:<9} {:>7} {:>7} {:>7} {:>8} {:>9} {:>10} {:>11}",
        "Typ", "n", "easy", "medium", "hart", "Laenge", "Schritte", "Raten %"
    );
    for cat in formatgen::Category::ALL {
        if let Some(st) = data.train_stats.get(&cat) {
            let (_, pct) = st.shortcut_baseline();
            println!(
                "{:<9} {:>7} {:>7} {:>7} {:>8} {:>9} {:>10.1} {:>11.1}",
                cat.short(),
                st.total,
                st.easy,
                st.medium,
                st.hard,
                format!("{}..{}", st.min_len, st.max_len),
                st.mean_steps(),
                pct
            );
        }
    }
    println!(
        "Nutzbytes    : {} (Training) + {} (Held-out)",
        data.total_train_payload(),
        data.total_val_payload()
    );
    println!(
        "Laengster    : {} B (Grenze MAX_RECORD_LEN 4096)",
        data.max_record_len()
    );
    println!(
        "Dubletten    : {} von {} Versuchen (Training)",
        data.train_report.duplicates, data.train_report.attempts
    );
}

/// Schreibt eine JSONL-Begleitdatei zum Quantoren-Korpus (lesbare Ansicht).
fn write_quant_jsonl(path: &std::path::Path, records: &[quant::GenRecord]) -> Result<()> {
    use std::io::Write;

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::fs::File::create(path)?;
    let mut w = std::io::BufWriter::new(file);
    for (i, r) in records.iter().enumerate() {
        let text: String = r.record.iter().map(|b| char::from(*b)).collect();
        let line = serde_json::json!({
            "id": format!("quant-{:05}", i),
            "typ": r.category.short(),
            "bewegung": r.category.movement(),
            "stufe": r.level.key(),
            "antwort": r.answer,
            "text": text,
        });
        writeln!(w, "{line}")?;
    }
    w.flush()?;
    Ok(())
}

/// Erzeugt den Korpus "Quantoren, Syllogistik und Mengen" (Familie 3, **D-024**).
///
/// Der Verifier ist die **erschoepfende Modellpruefung** in `src/data/quant.rs`:
/// ueber alle `2^(n*k)` Modelle (hoechstens 4096) werden Folgerung,
/// Erfuellbarkeit, Widerspruch und Entscheidbarkeit **berechnet**. Der Bericht
/// nennt die **Shortcut-Baseline** je Aufgabentyp.
fn cmd_generate_quant(opts: &cli::QuantGenOptions) -> Result<()> {
    let gen_opts = quant::Options {
        train_records: opts.records,
        val_percent: opts.val_percent,
        seed: opts.seed,
        category: None,
        level: None,
    };
    let data = quant::generate(&gen_opts)?;

    println!("Korpus       : Quantoren, Syllogistik und Mengen (Familie 3, D-024)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let note = |what: &str| -> String {
        let mut s = what.to_string();
        s.truncate(8);
        s
    };

    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry = write_shard_with_entry(
        &train_dir.join("shard-0000.bin"),
        &train_records,
        &note("quant-tr"),
    )?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Quantoren, Syllogistik und Mengen (Familie 3) - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    fill_quant_tasks(&mut train_manifest, &data.train_stats);
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    if !val_records.is_empty() {
        let val_entry = write_shard_with_entry(
            &val_dir.join("shard-0000.bin"),
            &val_records,
            &note("quant-va"),
        )?;
        let mut val_manifest = Manifest::new(
            opts.seed,
            format!(
                "Quantoren, Syllogistik und Mengen (Familie 3) - Held-out ({} Datensaetze)",
                val_records.len()
            ),
        );
        fill_quant_tasks(&mut val_manifest, &data.val_stats);
        val_manifest.shards.push(val_entry);
        val_manifest.save(val_dir.join("manifest.json"))?;
    }

    write_quant_jsonl(&opts.out_dir.join("jsonl/train.jsonl"), &data.train)?;
    if !data.val.is_empty() {
        write_quant_jsonl(&opts.out_dir.join("jsonl/val.jsonl"), &data.val)?;
    }

    report_quant(&data);
    println!("Trainingsordner: {}", train_dir.display());
    println!("JSONL (lesbar) : {}", opts.out_dir.join("jsonl").display());
    if !val_records.is_empty() {
        println!("Held-out       : {}", val_dir.display());
    }
    Ok(())
}

/// Bericht je Aufgabentyp samt Shortcut-Baseline.
fn report_quant(data: &quant::Generated) {
    println!("\n--- Aufgaben je Familie ---");
    println!(
        "{:<15} {:>7} {:>7} {:>7} {:>8} {:>9} {:>10} {:>11}",
        "Typ", "n", "easy", "medium", "hart", "Laenge", "Schritte", "Raten %"
    );
    for cat in quant::Category::ALL {
        if let Some(st) = data.train_stats.get(&cat) {
            let (_, pct) = st.shortcut_baseline();
            println!(
                "{:<15} {:>7} {:>7} {:>7} {:>8} {:>9} {:>10.1} {:>11.1}",
                cat.short(),
                st.total,
                st.easy,
                st.medium,
                st.hard,
                format!("{}..{}", st.min_len, st.max_len),
                st.mean_steps(),
                pct
            );
        }
    }
    println!(
        "Nutzbytes    : {} (Training) + {} (Held-out)",
        data.total_train_payload(),
        data.total_val_payload()
    );
    println!(
        "Laengster    : {} B (Grenze MAX_RECORD_LEN 4096)",
        data.max_record_len()
    );
    println!(
        "Dubletten    : {} von {} Versuchen (Training)",
        data.train_report.duplicates, data.train_report.attempts
    );
}

/// Fuellt `tasks` eines Manifests aus der Statistik des Quantoren-Korpus.
fn fill_quant_tasks(
    manifest: &mut Manifest,
    stats: &std::collections::BTreeMap<quant::Category, quant::TaskStat>,
) {
    for (cat, st) in stats {
        manifest.tasks.insert(cat.key().into(), st.total);
        for level in quant::Level::ALL {
            let n = match level {
                quant::Level::Easy => st.easy,
                quant::Level::Medium => st.medium,
                quant::Level::Hard => st.hard,
            };
            if n > 0 {
                manifest
                    .tasks
                    .insert(format!("level.{}.{}", cat.short(), level.key()), n);
            }
        }
        if st.unentschieden > 0 {
            manifest.tasks.insert(
                format!("answer.{}.unentschieden", cat.short()),
                st.unentschieden,
            );
        }
    }
}

/// Fuellt `tasks` eines Manifests aus der Statistik des Format-Korpus.
fn write_seq_jsonl(path: &std::path::Path, records: &[seq::GenRecord]) -> Result<()> {
    use std::io::Write;

    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let file = std::fs::File::create(path)?;
    let mut w = std::io::BufWriter::new(file);
    for (i, r) in records.iter().enumerate() {
        let text: String = r.record.iter().map(|b| char::from(*b)).collect();
        let line = serde_json::json!({
            "id": format!("seq-{:05}", i),
            "typ": r.category.short(),
            "bewegung": r.category.movement(),
            "stufe": r.level.key(),
            "antwort": r.answer,
            "kurzverfahren": r.shortcut,
            "text": text,
        });
        writeln!(w, "{line}")?;
    }
    w.flush()?;
    Ok(())
}

/// Erzeugt den Korpus "Zahlenfolgen und Regelausfuehrung" (**D-045**).
///
/// Der Verifier (`seq::verify`) liest **nur** Datensatz-Bytes und rechnet die
/// Antwort aus dem geschlossenen Regelkatalog neu. Die beiden Nutzerbeispiele
/// sind direkt enthalten: `1, 2, 3, 5, 6` (Luecke, Regel genannt) und
/// `1, 2, 4, 8` (naechstes Glied beim Faktor 2).
/// **Mehrere Familien in EIN Manifest** (n5, D-051) und die **Antwortform als
/// Korpus-Eigenschaft** (D-052, D-053).
///
/// Gemessener Anlass (O-D21): das sequenz-spezialisierte Modell ist auf der
/// Additionsfamilie **schlechter als die untrainierte Baseline** (PPL 351 ->
/// 2403, Faktor 6,8). Die Antwort darauf ist nicht mehr Menge je Familie,
/// sondern **mehrere Familien in einem Trainingslauf**.
///
/// Was die Funktion tut: die Shards aller Quellkorpora werden in den Zielordner
/// **kopiert** und die Shard-Metadaten (Datensaetze, Nutzlast, Dateigroesse,
/// Pruefsumme) **neu aus den kopierten Bytes** gerechnet - nicht aus dem
/// Quellmanifest uebernommen. Damit ist der Zielkorpus selbsttragend und seine
/// Zahlen sind am Ziel nachgemessen, nicht behauptet. Die Shard-Dateien werden
/// nach ihrer Herkunft umbenannt (`<familie>-<name>`), weil die Generatoren alle
/// `shard-0000.bin` heissen und sich sonst gegenseitig ueberschreiben wuerden.
///
/// Mit `--antwortform delta` wird **jeder** Datensatz zusaetzlich durch
/// `seq::forme_um_delta` gefuehrt: die `reparatur`-Antworten nennen dann die
/// Aenderung statt des absoluten Werts. Die Shards werden dabei **neu
/// geschrieben** (die Nutzlast aendert sich - ein absoluter Wert ist laenger als
/// eine Aenderung). Die Vorgabe `absolut` kopiert byteweise; der vorhandene
/// Korpus `data/kombi/train` bleibt damit unveraendert reproduzierbar.
fn cmd_data_combine(
    sources: &[PathBuf],
    out_dir: &Path,
    antwortform: shiro::data::seq::Antwortform,
) -> Result<()> {
    use shiro::data::manifest::Manifest;
    use shiro::data::seq::{Formwirkung, forme_um_delta};
    if sources.len() < 2 {
        shiro::error::bail!(
            "`data combine` braucht mindestens zwei Quellkorpora (`--src <ordner>`)"
        );
    }
    std::fs::create_dir_all(out_dir)
        .map_err(|e| shiro::error::anyhow!("Zielordner anlegen {}: {e}", out_dir.display()))?;

    let mut manifest = Manifest::new(
        0,
        &format!(
            "KOMBINIERT aus {} Familien (abgeleitet, kein eigener Wuerfelpfad)",
            sources.len()
        ),
    );
    let mut entries: Vec<shiro::data::manifest::ShardEntry> = Vec::new();
    let mut naechste_id: u32 = 0;
    // **Die Formbilanz** - was die Umstellung mit dem Korpus gemacht hat. Ohne
    // diese Zahlen waere nicht nachpruefbar, ob wirklich umgestellt wurde oder
    // nur der Schalter gesetzt war (die Lehre aus den Loop-Defekten D-048).
    let mut bilanz_gerendert = 0u64;
    let mut bilanz_schon_delta = 0u64;
    let mut bilanz_unberuehrt = 0u64;
    // **Zielnamen INNERHALB dieses Aufrufs** - nur so wird der echte
    // Namenszusammenstoss erkannt. Der frueher gepruefte Fall "Datei ist schon da"
    // war etwas anderes (ein zweiter Lauf in dasselbe Ziel) und sperrte den
    // Wiederaufbau des Korpus mit einer Meldung, die vom falschen Grund sprach.
    let mut zielnamen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut ueberschrieben = 0u64;

    println!("Kombinierter Korpus (n5, D-051)");
    println!("Quellen      : {}", sources.len());
    println!(
        "Antwortform  : {} ({})",
        antwortform.key(),
        if antwortform == shiro::data::seq::Antwortform::Absolut {
            "Shards werden byteweise kopiert"
        } else {
            "reparatur wird auf die Aenderung umgestellt"
        }
    );
    for src in sources {
        let manifest_pfad = src.join("manifest.json");
        if !manifest_pfad.is_file() {
            shiro::error::bail!(
                "Quelle ohne Manifest: {} - erwartet wird ein Ordner mit manifest.json",
                manifest_pfad.display()
            );
        }
        let quelle = Manifest::load(&manifest_pfad)?;
        let basis = Manifest::base_dir(&manifest_pfad);
        // **Der Familienname, nicht der letzte Pfadteil.** Alle Quellen heissen
        // `.../train` (oder `.../val`); der letzte Pfadteil ist damit fuer jede
        // Familie `train` und die Zieldateien haetten sich **gegenseitig
        // ueberschrieben** - derselbe Fehler wie der Namenszusammenstoss aus
        // D-048, hier in der Shard-Benennung. Bei einem Split-Namen wird deshalb
        // der Ordner DARUEBER genommen (`data/seq/train` -> `seq`).
        let letzter = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "quelle".to_string());
        let familie = if letzter == "train" || letzter == "val" {
            src.parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or(letzter.clone())
        } else {
            letzter.clone()
        };
        let mut rec_quelle = 0u64;
        let mut pay_quelle = 0u64;
        for e in &quelle.shards {
            let von = basis.join(&e.path);
            let ziel_name = format!("{familie}-{}", e.path);
            let nach = out_dir.join(&ziel_name);
            // **Kein stilles Ueberschreiben INNERHALB eines Aufrufs.** Zwei Quellen
            // mit demselben Familiennamen wuerden sonst denselben Shard doppelt
            // belegen und das Manifest zeigte auf einen Datensatz, der nicht mehr
            // dort liegt.
            if !zielnamen.insert(ziel_name.clone()) {
                shiro::error::bail!(
                    "Zielname schon belegt: {} - zwei Quellen tragen denselben Familiennamen; `--src` mit eindeutigen Ordnernamen angeben",
                    nach.display()
                );
            }
            // Ein **zweiter Lauf** in dasselbe Ziel ist dagegen erlaubt: `combine`
            // BAUT den Korpus, und ein Wiederaufbau muss moeglich sein (Runde 35 hat
            // genau das gebraucht, nachdem der Algebra-Shard neu erzeugt wurde). Die
            // Zahl wird berichtet, damit das Ueberschreiben nicht unsichtbar ist.
            if nach.exists() {
                ueberschrieben += 1;
            }
            // **Die Antwortform wird beim BAUEN gesetzt** (D-052/D-053), nicht in
            // der Runde. `absolut` kopiert byteweise - nur so bleibt der
            // vorhandene Korpus `data/kombi/train` unveraendert reproduzierbar.
            if antwortform == shiro::data::seq::Antwortform::Absolut {
                std::fs::copy(&von, &nach)
                    .map_err(|e| shiro::error::anyhow!("Shard kopieren {}: {e}", von.display()))?;
            } else {
                let quelle_shard = format::read_shard(&von)?;
                let mut neu: Vec<Vec<u8>> = Vec::with_capacity(quelle_shard.records.len());
                // Welche Datensaetze wirklich umgeschrieben wurden - nur an
                // DIESEN wird unten die geschriebene Datei gegengeprueft.
                let mut gerendert: Vec<usize> = Vec::new();
                for (i, rec) in quelle_shard.records.iter().enumerate() {
                    let (r, wirkung) = forme_um_delta(rec).map_err(|e| {
                        shiro::error::anyhow!(
                            "{} Datensatz {}: {e} - der Korpus truege sonst zwei Antwortformen",
                            von.display(),
                            i + 1
                        )
                    })?;
                    match wirkung {
                        Formwirkung::Gerendert => {
                            bilanz_gerendert += 1;
                            gerendert.push(i);
                        }
                        Formwirkung::SchonDelta => bilanz_schon_delta += 1,
                        Formwirkung::NichtBetroffen => bilanz_unberuehrt += 1,
                    }
                    neu.push(r);
                }
                // **Nur schreiben, wenn die Formachse diesen Shard wirklich
                // beruehrt.** Ein Shard ohne umgestellten Datensatz wird
                // **byteweise kopiert** - damit ist nachweisbar, dass fremde
                // Familien unberuehrt bleiben (Kopf und Note eingeschlossen), und
                // es wird nicht ohne Anlass ueber 100.000 Datensaetze neu
                // geschrieben.
                if gerendert.is_empty() {
                    std::fs::copy(&von, &nach).map_err(|e| {
                        shiro::error::anyhow!("Shard kopieren {}: {e}", von.display())
                    })?;
                } else {
                    // **Die Marke im Shard-Kopf nennt die Form, nicht die
                    // Familie.** Der Kopf hat nur `NOTE_SIZE` = 8 ASCII-Zeichen;
                    // die Familie steht im Dateinamen
                    // (`<familie>-shard-0000.bin`). Die Form ist die Angabe, die
                    // laut D-052 **immer** mitgenannt werden muss - wer einen
                    // Shard ohne Kontext in der Hand haelt, muss sehen koennen,
                    // welche Antwortform er traegt.
                    format::write_shard(&nach, &neu, "delta")?;
                    // **Gegenprobe an den GESCHRIEBENEN Bytes**, nicht an den
                    // gerechneten. Der Shard wird zurueckgelesen und muss ein
                    // FIXPUNKT der Umstellung sein: jede umgeschriebene Antwort
                    // traegt die Zeile `Form: Aenderung`. Bliebe eine absolut,
                    // truege der Korpus zwei Formen - genau der Fehler aus
                    // exp-025, hier auf Korpusebene.
                    let zurueck = format::read_shard(&nach)?;
                    if zurueck.records.len() != neu.len() {
                        shiro::error::bail!(
                            "{}: {} Datensaetze geschrieben, {} gelesen",
                            nach.display(),
                            neu.len(),
                            zurueck.records.len()
                        );
                    }
                    for (a, b) in zurueck.records.iter().zip(neu.iter()) {
                        if a != b {
                            shiro::error::bail!(
                                "{}: ein Datensatz ist nicht byteweise angekommen",
                                nach.display()
                            );
                        }
                    }
                    for i in &gerendert {
                        let rec = &zurueck.records[*i];
                        if !shiro::data::seq::ist_delta_form(&shiro::data::seq::task_in(rec)) {
                            shiro::error::bail!(
                                "{} Datensatz {} ist auch nach der Umstellung noch absolut",
                                nach.display(),
                                i + 1
                            );
                        }
                    }
                }
            }
            // **Neu gemessen am Ziel**, nicht aus dem Quellmanifest uebernommen.
            let raw = std::fs::read(&nach)?;
            let shard = format::read_shard(&nach)?;
            entries.push(shiro::data::manifest::ShardEntry {
                id: naechste_id,
                path: ziel_name,
                records: shard.records.len() as u64,
                payload_bytes: shard.payload_bytes(),
                file_size: raw.len() as u64,
                checksum: checksum_hex(&raw),
            });
            naechste_id += 1;
            rec_quelle += shard.records.len() as u64;
            pay_quelle += shard.payload_bytes();
        }
        for (k, v) in &quelle.tasks {
            *manifest.tasks.entry(k.clone()).or_insert(0) += v;
        }
        println!(
            "  {familie:<14} {} Shard(s), {rec_quelle} Datensaetze, {pay_quelle} B Nutzlast",
            quelle.shards.len()
        );
    }

    let (rec, pay) = entries.iter().fold((0u64, 0u64), |(r, p), e| {
        (r + e.records, p + e.payload_bytes)
    });
    manifest.shards = entries;
    manifest.save(&out_dir.join("manifest.json"))?;

    println!(
        "GESAMT       : {} Shards, {rec} Datensaetze, {pay} B Nutzlast",
        manifest.shards.len()
    );
    println!(
        "Aufgaben-Keys: {} (bei Namensgleichheit addiert)",
        manifest.tasks.len()
    );
    if antwortform == shiro::data::seq::Antwortform::Delta {
        println!(
            "Formbilanz   : {bilanz_gerendert} umgeschrieben, {bilanz_schon_delta} schon Delta, \
             {bilanz_unberuehrt} nicht betroffen"
        );
    }
    if ueberschrieben > 0 {
        println!(
            "Hinweis      : {ueberschrieben} Shard(s) im Ziel waren schon vorhanden und wurden \
             neu gebaut (Wiederaufbau in dasselbe Ziel)"
        );
    }
    println!("Manifest     : {}", out_dir.join("manifest.json").display());
    println!(
        "Pruefen      : SHIRO_DATA={} shiro validate-data",
        out_dir.display()
    );
    Ok(())
}

/// Erzeugt den Korpus "Algebra A1 - Terme mit Variablenbelegung" (**D-030** Stufe A1,
/// Eintritt **D-055**).
///
/// **Warum die Aufgaben-Schluessel ein `alg-`-Praefix tragen:** die `tasks`-Zuordnung
/// des Manifests ist **flach**, und `shiro data combine` **addiert** bei
/// Namensgleichheit (`D-051`). Ein zweites `typ.reparatur` aus dieser Familie wuerde
/// also die Zahl der Zahlenfolgen-Familie verfaelschen und jede Auswertung nach Typ
/// unbrauchbar machen.
/// Korpus "Zahlentheorie und Grundrechenarten" (Familie 7, `src/data/zahl.rs`).
///
/// Fuenf Aufgabentypen mit **gerechneten** Antworten, in zwei disjunkten Zahlenbaendern.
/// Der Denkweg steht im Datensatz, nicht nur die Antwort.
/// Korpus "Detektivisches Denken" (Familie 8, `src/data/detektiv.rs`).
///
/// Drei Verdaechtige, genau ein Taeter, die Unschuldigen sagen die Wahrheit. Die Antwort
/// entsteht durch erschoepfende Pruefung aller Welten - "nicht ableitbar" ist ein
/// gueltiges Ergebnis, wenn mehrere passen.
/// Korpus "Bruchrechnung" (Familie 9, `src/data/bruch.rs`).
fn cmd_generate_bruch(opts: &cli::BruchGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = bruch::generate(&bruch::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus       : Bruchrechnung (Familie 9)");
    println!("Seed         : {}", opts.seed);
    println!("Umfang       : {} Training, {} Held-out ({} %)", data.train.len(), data.val.len(), opts.val_percent);
    println!("Arten        : Kuerzen, Addieren, Vergleichen");
    println!("Baender      : Nenner 2-9 im Training, 11-97 im Held-out");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let te = write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "bru-trai")?;
    let mut tm = Manifest::new(opts.seed, format!("Bruchrechnung - Training ({} Datensaetze)", train_records.len()));
    tm.shards.push(te); tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "bru-val")?;
    let mut vm = Manifest::new(opts.seed, format!("Bruchrechnung - Held-out ({} Datensaetze)", val_records.len()));
    vm.shards.push(ve); vm.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

/// Korpus "Prozentrechnung" (Familie 10, `src/data/prozent.rs`).
///
/// Drei Richtungen (`W`, `G`, `p`), alle exakt: der Grundwert ist ein Vielfaches
/// von 100, deshalb faellt bei `W = k*p` keine Rundung an. Das Held-out fragt in
/// einer anderen Formulierung, die im Training nie vorkommt.
fn cmd_generate_prozent(opts: &cli::ProzentGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = prozent::generate(&prozent::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus       : Prozentrechnung (Familie 10)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    println!("Arten        : Prozentwert, Grundwert, Prozentsatz");
    println!("Baender      : k 1-9 / p 1-20 im Training, k 11-97 / p 1-99 im Held-out");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let te = write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "prz-tra")?;
    let mut tm = Manifest::new(
        opts.seed,
        format!("Prozentrechnung - Training ({} Datensaetze)", train_records.len()),
    );
    tm.shards.push(te);
    tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "prz-val")?;
    let mut vm = Manifest::new(
        opts.seed,
        format!("Prozentrechnung - Held-out ({} Datensaetze)", val_records.len()),
    );
    vm.shards.push(ve);
    vm.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

/// Korpus "Vielfalt statt Wiederholung" (Familie 16, `src/data/vielfalt.rs`).
///
/// **Der Gegenversuch zur Vorlagenarmut.** In `regel.rs` wurde gemessen: 400 Datensaetze
/// mit genau **einer** Vorlage. Wer die kennt, beantwortet alle dreissigtausend, ohne zu
/// rechnen. Hier ist derselbe Aufgabentyp in **zwanzig Satzbaumustern** je Band - und die
/// Baender trennen nicht nur die Steigungen, sondern auch die Muster.
fn cmd_generate_vielfalt(opts: &cli::VielfaltGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = vielfalt::generate(&vielfalt::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus       : Vielfalt statt Wiederholung (Familie 16)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    println!(
        "Muster       : {} je Band, Baender getrennt (Training 0-19, Held-out 20-39)",
        vielfalt::MUSTER_JE_BAND
    );
    println!("Baender      : Steigung 2-4 im Training, 5-7 im Held-out");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let te =
        write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "viel-tra")?;
    let mut tm = Manifest::new(
        opts.seed,
        format!("Vielfalt statt Wiederholung - Training ({} Datensaetze)", train_records.len()),
    );
    tm.shards.push(te);
    tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "viel-val")?;
    let mut vm = Manifest::new(
        opts.seed,
        format!("Vielfalt statt Wiederholung - Held-out ({} Datensaetze)", val_records.len()),
    );
    vm.shards.push(ve);
    vm.save(val_dir.join("manifest.json"))?;

    println!("Trainingskorpus: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    println!("Pruefen        : SHIRO_DATA={} shiro validate-data", train_dir.display());
    Ok(())
}

/// Korpus "Einheiten und Umrechnung" (Familie 11, `src/data/einheit.rs`).
///
/// Fuenf Arten, alle exakt: `km/h` wird als `1000 m / 3600 s` zerlegt, das Tempo
/// geht ueber `3.6` auf, und beim Weg kuerzt sich `h` heraus. Der Denkweg nennt
/// die Einheiten selbst - "Zahl plus Etikett" besteht die Probe nicht.
fn cmd_generate_einheit(opts: &cli::EinheitGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = einheit::generate(&einheit::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus       : Einheiten und Umrechnung (Familie 11)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    println!("Arten        : Zerlegen, Tempo, Laenge, Zeit, Weg");
    println!(
        "Baender      : k 1-9 / km-min 1-20 im Training, k 11-97 / km-min 1-500 im Held-out"
    );

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let te =
        write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "einh-tra")?;
    let mut tm = Manifest::new(
        opts.seed,
        format!("Einheiten und Umrechnung - Training ({} Datensaetze)", train_records.len()),
    );
    tm.shards.push(te);
    tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "einh-val")?;
    let mut vm = Manifest::new(
        opts.seed,
        format!("Einheiten und Umrechnung - Held-out ({} Datensaetze)", val_records.len()),
    );
    vm.shards.push(ve);
    vm.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

/// Korpus "Regel anwenden" (Familie 12, `src/data/regel.rs`).
///
/// Die Regel steht im Aufgabentext, die Steigung `a` ist zwischen Training und
/// Held-out **disjunkt**: wer die Zuordnung Aufgabe -> Antwort auswendig gelernt
/// hat, kann die Held-out-Aufgabe nicht beantworten.
fn cmd_generate_regel(opts: &cli::RegelGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = regel::generate(&regel::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus       : Regel anwenden (Familie 12)");
    println!("Seed         : {}", opts.seed);
    println!("Umfang       : {} Training, {} Held-out ({} %)", data.train.len(), data.val.len(), opts.val_percent);
    println!("Arten        : f(x) = a*x + b, Wert an der Stelle x");
    println!("Baender      : Steigung 2-4 im Training, 5-7 im Held-out");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let te = write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "regl-tra")?;
    let mut tm = Manifest::new(opts.seed, format!("Regel anwenden - Training ({} Datensaetze)", train_records.len()));
    tm.shards.push(te); tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "regl-val")?;
    let mut vm = Manifest::new(opts.seed, format!("Regel anwenden - Held-out ({} Datensaetze)", val_records.len()));
    vm.shards.push(ve); vm.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

/// Korpus "Gleichungen loesen" (Familie 13, `src/data/gleichung.rs`).
///
/// Zwei Typen, beide exakt ganzzahlig: `a*x + b = c` und `a/b = x/d`. Der Weg
/// traegt die Umformung, nicht nur das Ergebnis.
fn cmd_generate_gleichung(opts: &cli::GleichungGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = gleichung::generate(&gleichung::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus       : Gleichungen loesen (Familie 13)");
    println!("Seed         : {}", opts.seed);
    println!("Umfang       : {} Training, {} Held-out ({} %)", data.train.len(), data.val.len(), opts.val_percent);
    println!("Arten        : a*x + b = c (linear), a/b = x/d (Verhaeltnis)");
    println!("Baender      : Koeffizient a 2-5 im Training, 6-9 im Held-out");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let te = write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "glg-tra")?;
    let mut tm = Manifest::new(opts.seed, format!("Gleichungen loesen - Training ({} Datensaetze)", train_records.len()));
    tm.shards.push(te); tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "glg-val")?;
    let mut vm = Manifest::new(opts.seed, format!("Gleichungen loesen - Held-out ({} Datensaetze)", val_records.len()));
    vm.shards.push(ve); vm.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

/// Korpus "Potenzen und Wurzeln" (Familie 14, `src/data/potenzen.rs`).
///
/// Drei Typen ohne Fliesskommazahl: die Wurzel geht immer auf, das Potenzgesetz
/// addiert nur die Exponenten.
fn cmd_generate_potenzen(opts: &cli::PotenzenGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = potenzen::generate(&potenzen::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus       : Potenzen und Wurzeln (Familie 14)");
    println!("Seed         : {}", opts.seed);
    println!("Umfang       : {} Training, {} Held-out ({} %)", data.train.len(), data.val.len(), opts.val_percent);
    println!("Arten        : a^n, sqrt(q), a^m * a^n");
    println!("Baender      : Basis 2-5 / Wurzel 2-9 im Training, Basis 6-9 / Wurzel 11-20 im Held-out");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let te = write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "pot-tra")?;
    let mut tm = Manifest::new(opts.seed, format!("Potenzen und Wurzeln - Training ({} Datensaetze)", train_records.len()));
    tm.shards.push(te); tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "pot-val")?;
    let mut vm = Manifest::new(opts.seed, format!("Potenzen und Wurzeln - Held-out ({} Datensaetze)", val_records.len()));
    vm.shards.push(ve); vm.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

/// Korpus "Geometrie" (`src/data/geometrie.rs`).
///
/// Umfang, Flaeche, Kreis und Pythagoras; Pi steht als `314 / 100` im Weg, damit
/// keine Nachkommastelle vorhergesagt werden muss.
fn cmd_generate_geometrie(opts: &cli::GeometrieGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = geometrie::generate(&geometrie::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus       : Geometrie");
    println!("Seed         : {}", opts.seed);
    println!("Umfang       : {} Training, {} Held-out ({} %)", data.train.len(), data.val.len(), opts.val_percent);
    println!("Arten        : Rechteck, Dreieck, Kreis, Pythagoras");
    println!("Baender      : kleine Zahlenfenster im Training, grosse im Held-out (disjunkt)");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let te = write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "geo-tra")?;
    let mut tm = Manifest::new(opts.seed, format!("Geometrie - Training ({} Datensaetze)", train_records.len()));
    tm.shards.push(te); tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "geo-val")?;
    let mut vm = Manifest::new(opts.seed, format!("Geometrie - Held-out ({} Datensaetze)", val_records.len()));
    vm.shards.push(ve); vm.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

/// Korpus "Folgen" (`src/data/folge.rs`).
///
/// Arithmetisch und geometrisch, gesucht ist das n-te Glied, die Differenz oder
/// der Quotient. Der bandbestimmende Parameter `d` bzw. `q` ist disjunkt.
fn cmd_generate_folge(opts: &cli::FolgeGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = folge::generate(&folge::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus       : Folgen");
    println!("Seed         : {}", opts.seed);
    println!("Umfang       : {} Training, {} Held-out ({} %)", data.train.len(), data.val.len(), opts.val_percent);
    println!("Arten        : n-tes Glied, Differenz, Quotient");
    println!("Baender      : d 2-7 / q 2-4 im Training, d 11-20 / q 7-9 im Held-out");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let te = write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "fol-tra")?;
    let mut tm = Manifest::new(opts.seed, format!("Folgen - Training ({} Datensaetze)", train_records.len()));
    tm.shards.push(te); tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "fol-val")?;
    let mut vm = Manifest::new(opts.seed, format!("Folgen - Held-out ({} Datensaetze)", val_records.len()));
    vm.shards.push(ve); vm.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

fn cmd_generate_detektiv(opts: &cli::DetektivGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let gen_opts = detektiv::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    };
    let data = detektiv::generate(&gen_opts)?;

    println!("Korpus       : Detektivisches Denken (Familie 8)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    println!("Antworten    : Taeter, 'nicht ableitbar', 'widerspruechlich'");
    println!("Pruefung     : erschoepfend ueber alle Verdaechtigen, keine Heuristik");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry =
        write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "det-trai")?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!("Detektivisches Denken - Training ({} Datensaetze)", train_records.len()),
    );
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    let val_entry =
        write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "det-val")?;
    let mut val_manifest = Manifest::new(
        opts.seed,
        format!("Detektivisches Denken - Held-out ({} Datensaetze)", val_records.len()),
    );
    val_manifest.shards.push(val_entry);
    val_manifest.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

fn cmd_generate_zahl(opts: &cli::ZahlGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let gen_opts = zahl::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    };
    let data = zahl::generate(&gen_opts)?;

    println!("Korpus       : Zahlentheorie und Grundrechenarten (Familie 7)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    println!("Arten        : Division mit Rest, ggT, Primzahltest, Teilbarkeit, Modulo");
    println!("Baender      : Training kleine Zahlen, Held-out grosse; die Mengen ueberlappen nicht");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry =
        write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "zahl-tra")?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Zahlentheorie und Grundrechenarten - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    let val_entry =
        write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "zahl-val")?;
    let mut val_manifest = Manifest::new(
        opts.seed,
        format!(
            "Zahlentheorie und Grundrechenarten - Held-out-Band ({} Datensaetze)",
            val_records.len()
        ),
    );
    val_manifest.shards.push(val_entry);
    val_manifest.save(val_dir.join("manifest.json"))?;

    println!();
    println!("Trainingsordner: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    println!(
        "Pruefen        : SHIRO_DATA={} shiro validate-data",
        train_dir.display()
    );
    Ok(())
}

fn cmd_generate_rechnen(opts: &cli::RechnenGenOptions) -> Result<()> {
    if !(1..=100).contains(&opts.val_percent) || !(1..=100).contains(&opts.heldout_percent) {
        shiro::error::bail!("--val-percent und --heldout-percent muessen zwischen 1 und 100 liegen");
    }
    let split_count = |percent: usize| -> Result<usize> {
        opts.records.checked_mul(percent)
            .map(|n| (n / 100).max(1))
            .ok_or_else(|| shiro::error::anyhow!("Split-Groesse laeuft ueber"))
    };
    let gen_opts = rechnen::Options {
        records: opts.records,
        val_records: split_count(opts.val_percent)?,
        heldout_records: split_count(opts.heldout_percent)?,
        seed: opts.seed,
        max_operand: opts.max_operand,
    };
    let data = rechnen::generate(&gen_opts)?;
    rechnen::write(&data, &opts.out_dir, opts.seed, opts.max_operand)?;
    println!("Korpus       : Grundrechenarten (rechnen-v1)");
    println!("Seed         : {}", opts.seed);
    println!("Aufgaben     : {} Training, {} Val, {} Held-out", data.train.len(), data.val.len(), data.heldout.len());
    println!("Operationen  : +, -, *, /; eindeutige Faelle, zufaellige Splits ohne Ueberlappung");
    println!("Zahlenbereich: 1 bis {} (Division geht ohne Rest auf)", opts.max_operand);
    println!("Ausgabe      : {}", opts.out_dir.display());
    Ok(())
}

fn cmd_generate_algebra(opts: &cli::AlgebraGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let gen_opts = algebra::Options {
        train_records: opts.records,
        val_percent: opts.val_percent,
        seed: opts.seed,
    };
    let data = algebra::generate(&gen_opts)?;

    println!("Korpus       : Algebra A1 - Terme mit Variablenbelegung (D-030 Stufe A1, D-055)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    println!(
        "Baender      : Training a2=0 (linear), Held-out a2>=1 (quadratisch); \
Koeffizienten und Belegung ueberlappen nicht"
    );

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry = write_shard_with_entry(
        &train_dir.join("shard-0000.bin"),
        &train_records,
        "alg-trai",
    )?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Algebra A1 - Terme mit Variablenbelegung (D-030/D-055) - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    fill_algebra_tasks(&mut train_manifest, &data.train_stats);
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    let val_entry =
        write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "alg-val")?;
    let mut val_manifest = Manifest::new(
        opts.seed,
        format!(
            "Algebra A1 - Held-out-Band (D-030/D-055) - {} Datensaetze",
            val_records.len()
        ),
    );
    fill_algebra_tasks(&mut val_manifest, &data.val_stats);
    val_manifest.shards.push(val_entry);
    val_manifest.save(val_dir.join("manifest.json"))?;

    println!();
    for (name, stats, n) in [
        ("Training", &data.train_stats, train_records.len()),
        ("Held-out", &data.val_stats, val_records.len()),
    ] {
        println!(
            "{name:<10}   : {n} Datensaetze, laengster Datensatz {} B",
            data.max_record_len()
        );
        for (cat, st) in stats {
            println!(
                "  {:<16} {:>6}  (leicht {}, mittel {}, schwer {})  Bewegung {}",
                cat.short(),
                st.total,
                st.easy,
                st.medium,
                st.hard,
                cat.movement()
            );
        }
    }
    report_algebra(&data);
    println!();
    println!("Ziel         : {}", opts.out_dir.display());
    println!(
        "Pruefen      : SHIRO_DATA={} shiro validate-data",
        train_dir.display()
    );
    Ok(())
}

/// Bericht der Algebra-Familie: **Antwortraum** und **Kurzstrategie-Baseline** je
/// Aufgabentyp (`O-A30`).
///
/// Die Messung ist der Grund, warum dieser Bericht existiert: die erste Fassung hatte
/// bei `alg-vergleich` **eine** Antwort (100 %). Ohne diese Zahl sieht ein Aufgabentyp,
/// der immer dasselbe antwortet, wie eine geloeste Aufgabe aus.
fn report_algebra(data: &algebra::Generated) {
    for (name, liste, stats) in [
        ("Training", &data.train, &data.train_stats),
        ("Held-out", &data.val, &data.val_stats),
    ] {
        if liste.is_empty() {
            continue;
        }
        let treffer = algebra::kurzstrategie_treffer(liste);
        println!("\n--- Kurzstrategie-Baseline ({name}, O-A30) ---");
        print!(
            "{:<15} {:>7} {:>7} {:>10} {:>8}",
            "Typ", "n", "Antw.", "Mehrheit", "%"
        );
        for (key, _) in &treffer {
            print!(" {:>11}", key);
        }
        println!();
        for cat in algebra::Category::ALL {
            let Some(st) = stats.get(&cat) else {
                continue;
            };
            let (haeufig, pct) = st.shortcut_baseline();
            print!(
                "{:<15} {:>7} {:>7} {:>10} {:>8.1}",
                cat.short(),
                st.total,
                st.distinct_answers(),
                haeufig,
                pct
            );
            for (_, je_typ) in &treffer {
                let n = je_typ.get(&cat).copied().unwrap_or(0);
                print!(" {:>10.1}%", n as f64 * 100.0 / st.total as f64);
            }
            println!();
        }
    }
}

/// Schreibt die Aufgaben-Zuordnung des Algebra-Korpus ins Manifest.
fn fill_algebra_tasks(
    manifest: &mut Manifest,
    stats: &std::collections::BTreeMap<
        shiro::data::algebra::Category,
        shiro::data::algebra::TaskStat,
    >,
) {
    use shiro::data::algebra::Level;
    for (cat, st) in stats {
        manifest.tasks.insert(cat.key().into(), st.total);
        manifest.tasks.insert(
            format!("bewegung.{}.{}", cat.short(), cat.movement()),
            st.total,
        );
        for (level, n) in [
            (Level::Easy, st.easy),
            (Level::Medium, st.medium),
            (Level::Hard, st.hard),
        ] {
            if n > 0 {
                manifest
                    .tasks
                    .insert(format!("level.{}.{}", cat.short(), level.key()), n);
            }
        }
    }
}

/// Erzeugt den Korpus "Formel-Verstaendnis und Funktion" (Mathematik-Stufe **A2/A3**
/// nach **`D-030`**).
///
/// **Warum die Aufgaben-Schluessel ein `fkt-`-Praefix tragen:** die `tasks`-Zuordnung
/// des Manifests ist **flach**, und `shiro data combine` **addiert** bei
/// Namensgleichheit (`D-051`). Ein zweites `typ.reparatur` aus dieser Familie wuerde
/// also die Zahl der Zahlenfolgen-Familie verfaelschen und jede Auswertung nach Typ
/// unbrauchbar machen.
fn cmd_generate_formel(opts: &cli::FormelGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let gen_opts = formel::Options {
        train_records: opts.records,
        val_percent: opts.val_percent,
        seed: opts.seed,
    };
    let data = formel::generate(&gen_opts)?;

    println!("Korpus       : Formel-Verstaendnis und Funktion (D-030 Stufen A2/A3)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    println!(
        "Baender      : Training k 1..60, |m| 1..4, b 1..60; \
Held-out k 61..100, |m| 5..8, b 61..100 - in jeder Groesse disjunkt"
    );

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry = write_shard_with_entry(
        &train_dir.join("shard-0000.bin"),
        &train_records,
        "fkt-trai",
    )?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Formel-Verstaendnis und Funktion (D-030 A2/A3) - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    fill_formel_tasks(&mut train_manifest, &data.train_stats);
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    let val_entry =
        write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "fkt-val")?;
    let mut val_manifest = Manifest::new(
        opts.seed,
        format!(
            "Formel-Verstaendnis und Funktion (D-030 A2/A3) - Held-out-Band - {} Datensaetze",
            val_records.len()
        ),
    );
    fill_formel_tasks(&mut val_manifest, &data.val_stats);
    val_manifest.shards.push(val_entry);
    val_manifest.save(val_dir.join("manifest.json"))?;

    println!();
    for (name, stats, n, bericht) in [
        (
            "Training",
            &data.train_stats,
            train_records.len(),
            &data.train_report,
        ),
        (
            "Held-out",
            &data.val_stats,
            val_records.len(),
            &data.val_report,
        ),
    ] {
        println!(
            "{name:<10}   : {n} Datensaetze, laengster Datensatz {} B",
            data.max_record_len()
        );
        for (cat, st) in stats {
            println!(
                "  {:<16} {:>6}  (leicht {}, mittel {}, schwer {})  Bewegung {}",
                cat.short(),
                st.total,
                st.easy,
                st.medium,
                st.hard,
                cat.movement()
            );
        }
        println!(
            "  Ziehung       : {} Versuche, davon Band {} / nicht baubar {} / Dubletten {} / \
Selbstpruefung {} - Vorrat erschoepft: {}",
            bericht.versuche,
            bericht.band_verworfen,
            bericht.nicht_baubar,
            bericht.dubletten,
            bericht.selbstpruefung,
            if bericht.vorrat_erschoepft {
                "ja"
            } else {
                "nein"
            }
        );
    }
    report_formel(&data)?;
    println!();
    println!("Ziel         : {}", opts.out_dir.display());
    println!(
        "Pruefen      : SHIRO_DATA={} shiro validate-data",
        train_dir.display()
    );
    Ok(())
}

/// Bericht der Formel-Familie: **Antwortraum** und **Kurzstrategie-Baseline** je
/// Aufgabentyp - und das **`D-059`-Gate**.
///
/// Die Messung ist der Grund, warum dieser Bericht existiert: in der Algebra-Familie
/// hatte `alg-vergleich` **eine** Antwort (100 %). Ohne diese Zahl sieht ein
/// Aufgabentyp, der immer dasselbe antwortet, wie eine geloeste Aufgabe aus.
///
/// **Das Gate ist die zweite Haelfte der Lehre.** Eine Messung, die niemand
/// auswertet, ist so wertlos wie eine Pruefung ohne Aufrufer: hat ein Typ nur **eine**
/// Antwort, endet der Befehl mit **Exit-Code ungleich null**. Stille war der Grund,
/// warum der Algebra-Defekt eine ganze Runde ueberlebt hat.
fn report_formel(data: &formel::Generated) -> Result<()> {
    let mut verletzt: Vec<String> = Vec::new();
    for (name, liste, stats) in [
        ("Training", &data.train, &data.train_stats),
        ("Held-out", &data.val, &data.val_stats),
    ] {
        if liste.is_empty() {
            continue;
        }
        let treffer = formel::kurzstrategie_treffer(liste);
        println!("\n--- Kurzstrategie-Baseline ({name}, D-059) ---");
        print!(
            "{:<15} {:>7} {:>7} {:>10} {:>8}",
            "Typ", "n", "Antw.", "Mehrheit", "%"
        );
        for (key, _) in &treffer {
            print!(" {:>11}", key);
        }
        println!();
        for cat in formel::Category::ALL {
            let Some(st) = stats.get(&cat) else {
                continue;
            };
            let (haeufig, pct) = st.shortcut_baseline();
            print!(
                "{:<15} {:>7} {:>7} {:>10} {:>8.1}",
                cat.short(),
                st.total,
                st.distinct_answers(),
                haeufig,
                pct
            );
            for (_, je_typ) in &treffer {
                let n = je_typ.get(&cat).copied().unwrap_or(0);
                print!(" {:>10.1}%", n as f64 * 100.0 / st.total as f64);
            }
            println!();
            if st.distinct_answers() < 2 {
                verletzt.push(format!(
                    "{} im Band {name}: nur EINE Antwort (`{haeufig}`, {pct:.1} %)",
                    cat.short()
                ));
            }
        }
    }
    if !verletzt.is_empty() {
        shiro::error::bail!(
            "D-059-Gate VERLETZT - ein Aufgabentyp mit nur einer Antwort trainiert eine \
             Konstante: {}",
            verletzt.join(" | ")
        );
    }
    Ok(())
}

/// Schreibt die Aufgaben-Zuordnung des Formel-Korpus ins Manifest.
fn fill_formel_tasks(
    manifest: &mut Manifest,
    stats: &std::collections::BTreeMap<
        shiro::data::formel::Category,
        shiro::data::formel::TaskStat,
    >,
) {
    use shiro::data::formel::Level;
    for (cat, st) in stats {
        manifest.tasks.insert(cat.key().into(), st.total);
        manifest.tasks.insert(
            format!("bewegung.{}.{}", cat.short(), cat.movement()),
            st.total,
        );
        for (level, n) in [
            (Level::Easy, st.easy),
            (Level::Medium, st.medium),
            (Level::Hard, st.hard),
        ] {
            if n > 0 {
                manifest
                    .tasks
                    .insert(format!("level.{}.{}", cat.short(), level.key()), n);
            }
        }
    }
}

fn cmd_generate_kontext(opts: &cli::KontextGenOptions) -> Result<()> {
    let gen_opts = kontext::Options {
        n: opts.records,
        seed: opts.seed,
        val_percent: opts.val_percent,
    };
    let aufgaben = kontext::generate(&gen_opts)?;

    // Derselbe Umbruch, den der Generator fuer seine Wertebaender benutzt: alles davor
    // ist Training, alles danach Held-out. Wuerde hier anders geteilt, laege ein Teil der
    // Held-out-Aufgaben im Training und die Messung waere wertlos.
    let umbruch = (0..opts.records)
        .position(|i| i * 100 / opts.records.max(1) >= 100 - opts.val_percent)
        .unwrap_or(opts.records)
        .min(aufgaben.len());
    let (train, val) = aufgaben.split_at(umbruch);

    println!("Korpus       : Kontextaufgaben (bekannt, gesucht, Formel, Ergebnis)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        train.len(),
        val.len(),
        opts.val_percent
    );
    let luecken = aufgaben.iter().filter(|a| a.luecke).count();
    println!("Ohne Angabe  : {luecken} Aufgaben mit `nicht ableitbar`");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = train.iter().map(|a| a.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = val.iter().map(|a| a.record.clone()).collect();

    let train_entry =
        write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "kntx-tra")?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Kontextaufgaben - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    if !val_records.is_empty() {
        let val_entry =
            write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "kntx-val")?;
        let mut val_manifest = Manifest::new(
            opts.seed,
            format!(
                "Kontextaufgaben - Held-out ({} Datensaetze)",
                val_records.len()
            ),
        );
        val_manifest.shards.push(val_entry);
        val_manifest.save(val_dir.join("manifest.json"))?;
        println!("Held-out     : {}", val_dir.display());
    }

    println!("Trainingskorpus: {}", train_dir.display());
    Ok(())
}

fn cmd_preflight(dir: &Path, manifest: &str, max_fremd: f64) -> Result<()> {
    // Ein Korpusordner traegt entweder direkt die Shards (kombiniert) oder `train/` und
    // `val/` (aus einem Generator).
    let (train, val) = {
        let t = dir.join("train");
        if t.is_dir() {
            (t, Some(dir.join("val")))
        } else {
            (dir.to_path_buf(), None)
        }
    };
    let b = preflight::pruefe(&train, manifest)?;

    println!("Vorflugpruefung");
    println!("Korpus       : {}", train.display());
    println!("Shards       : {}", b.shards);
    println!("Datensaetze  : {}", b.records);
    println!("Aufgaben     : {} Bytes", b.aufgaben_bytes);
    println!(
        "Fremdtext    : {} Bytes ({:.1} %, Schwelle {:.1} %)",
        b.fremd_bytes,
        b.fremdanteil(),
        max_fremd
    );
    if b.umschrift.is_empty() {
        println!("Umschrift    : keine gefunden");
    } else {
        let liste: Vec<String> = b
            .umschrift
            .iter()
            .take(6)
            .map(|(f, n)| format!("{f} ({n}x)"))
            .collect();
        println!("Umschrift    : {}", liste.join(", "));
    }

    if let Some(v) = val {
        if v.is_dir() {
            let gemeinsam = preflight::trennung(&train, &v, manifest)?;
            println!(
                "Trennung     : {gemeinsam} gemeinsame Datensaetze zwischen Training und Held-out"
            );
            if gemeinsam > 0 {
                shiro::error::bail!(
                    "Training und Held-out teilen {gemeinsam} Datensaetze - die Messung waere wertlos"
                );
            }
        }
    }

    preflight::erzwinge(&b, max_fremd)?;
    println!("Ergebnis     : bestanden");
    Ok(())
}

/// **Vielfalt messen** (`src/data/vielfaltmessung.rs`, Runde 267).
///
/// Zählt, wie viele Datensätze in einem Ordner wirklich **verschieden** sind.
/// Das Modul existierte seit Runde 480 - und war nie verdrahtet.
fn cmd_vielfalt_messen(dir: &std::path::Path) -> Result<()> {
    let b = vielfaltmessung::messe(dir)?;
    println!("Ordner      : {}", dir.display());
    println!("Gelesen     : {}", b.gelesen);
    println!("Verschieden : {}", b.eindeutig);
    println!("Ausbeute    : {:.1} %", b.ausbeute());
    println!("Verdaechtig : {}", if b.ist_verdaechtig() { "JA - unter 50 %" } else { "nein" });
    Ok(())
}

/// **Curriculum-Plan ausgeben** (`src/data/curriculum.rs`, Runde 266).
///
/// Liest die Familien des Korpus und zeigt, welche in welcher Phase mit welchem
/// Anteil gezogen werden. Schrittweise und mit alten Familien im Zug - das
/// verhindert den R2-Fehler (zu fruehes Mischen) und Catastrophic Forgetting.
fn cmd_curriculum(dir: &std::path::Path) -> Result<()> {
    use std::collections::HashMap;

    let mut verfuegbar: HashMap<String, usize> = HashMap::new();
    if let Ok(eintraege) = std::fs::read_dir(dir) {
        for e in eintraege.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            // **Datensaetze zaehlen, nicht Shard-Dateien.** Jede Familie hat genau
            // eine `.bin` - die Zahl stand vorher immer bei 1, und damit waren
            // alle Curriculum-Anteile 1. Das Manifest trägt die echte Anzahl.
            let mut n = 0usize;
            let kandidat = p.join("train/manifest.json");
            let manifest = if kandidat.exists() {
                kandidat
            } else {
                p.join("manifest.json")
            };
            if let Ok(text) = std::fs::read_to_string(&manifest) {
                if let Ok(m) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(shards) = m.get("shards").and_then(|s| s.as_array()) {
                        for s in shards {
                            n += s.get("records").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                        }
                    }
                }
            }
            if n == 0 {
                n = std::fs::read_dir(&p)
                    .map(|r| r.flatten().filter(|x| x.path().extension().and_then(|s| s.to_str()) == Some("bin")).count())
                    .unwrap_or(0);
            }
            if n > 0 {
                verfuegbar.insert(e.file_name().to_string_lossy().to_string(), n);
            }
        }
    }
    if verfuegbar.is_empty() {
        println!("Keine Familien mit Shards in {}", dir.display());
        return Ok(());
    }

    println!("Korpus: {}", dir.display());
    println!("Familien: {}", verfuegbar.len());
    println!();
    for i in 0..curriculum::PHASEN.len() {
        let z = curriculum::ziehung(i, 10_000, &verfuegbar)?;
        println!("Phase {} - {}", i + 1, z.phase);
        let mut anteile: Vec<_> = z.anteile.iter().collect();
        anteile.sort_by(|a, b| b.1.cmp(a.1));
        for (familie, n) in anteile.iter().take(8) {
            println!("  {:<16} {:>6}  ({:>4.1} %)", familie, n, 100.0 * **n as f64 / z.gesamt as f64);
        }
        println!();
    }
    Ok(())
}

/// **Trainingsdaten sichern** (`src/data/backup.rs`, Runde 264).
///
/// Kopiert den Korpus rekursiv nach `O:\shiro` und meldet, was passiert ist.
/// Es wird **nie gelöscht** - erst sichern, dann darf am Ursprung etwas weg.
fn cmd_backup(quelle: &std::path::Path, ziel: &std::path::Path) -> Result<()> {
    let b = backup::sichere(quelle, ziel)?;
    println!("Quelle      : {}", quelle.display());
    println!("Ziel        : {}", ziel.display());
    println!("Kopiert     : {} Dateien", b.dateien);
    println!("Unveraendert: {} Dateien", b.unveraendert);
    println!("Bytes       : {}", b.bytes);
    println!("MB          : {:.1}", b.bytes as f64 / 1048576.0);
    println!("Loeschung   : keine - Backup kopiert nur");
    Ok(())
}

/// **Zweisprachig machen** (`src/data/sprachmix.rs`, Runde 499).
///
/// Setzt auf jeden Datensatz eine **Sprachmarke** und erzeugt aus jedem n-ten eine
/// englische Fassung. Die Rechnung bleibt dieselbe, nur die Aufgabenstellung wechselt -
/// und **die Marke verhindert den Verdraengungseffekt** aus Regel R1.
fn cmd_sprachmix(quelle: &std::path::Path, ziel: &std::path::Path, en_jeder: usize) -> Result<()> {
    let opts = sprachmix::Optionen { en_jeder, paraphrase: true };
    let bericht = sprachmix::verarbeite(quelle, ziel, opts)?;

    println!("Quelle        : {}", quelle.display());
    println!("Ziel          : {}", ziel.display());
    println!(
        "Schalter      : jeder {}te bekommt eine englische Fassung{}",
        en_jeder,
        if en_jeder == 0 { " (nur markieren)" } else { "" }
    );
    println!("Deutsch       : {}", bericht.deutsch);
    println!("Englisch      : {}", bericht.englisch);
    println!("Englisch-Anteil: {:.1} %", bericht.en_anteil());
    println!("Shards        : {}", bericht.shards);
    println!("Pruefung      : jede Fassung traegt eine Sprachmarke");
    Ok(())
}

/// Korpus "Geschlossene Form" (`src/data/geschlossen.rs`).
///
/// **Umformung statt Auswertung.** Eine rekursiv gegebene Folge soll in ihre
/// geschlossene Form gebracht und damit gerechnet werden - Fibonacci mit Binet,
/// die Gauss-Summe, die geometrische Reihe, die Quadratzahl-Summe. Wer nur die
/// Rekursion auswertet, braucht n Schritte; wer die Form kennt, einen.
///
/// Die Antwort ist **ganzzahlig** gegen die Rekursion geprueft; die geschlossene
/// Form steht als Formel im Denkweg, nicht als gerundete Zahl.
fn cmd_generate_geschlossen(opts: &cli::GeschlossenGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = geschlossen::generate(&geschlossen::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus        : Geschlossene Form (Umformung)");
    println!("Seed          : {}", opts.seed);
    println!(
        "Umfang        : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    println!("Training      : Fibonacci (Binet), Summe der ersten n Zahlen (Gauss)");
    println!("Held-out      : Geometrische Reihe, Summe der Quadratzahlen");
    println!("Pruefung      : exakt ganzzahlig gegen die Rekursion");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|a| a.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|a| a.record.clone()).collect();

    let te = write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "geschl-t")?;
    let mut tm = Manifest::new(
        opts.seed,
        format!("Geschlossene Form - Training ({} Datensaetze)", train_records.len()),
    );
    tm.shards.push(te);
    tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "geschl-v")?;
    let mut vm = Manifest::new(
        opts.seed,
        format!("Geschlossene Form - Held-out ({} Datensaetze)", val_records.len()),
    );
    vm.shards.push(ve);
    vm.save(val_dir.join("manifest.json"))?;

    println!("Trainingskorpus: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

/// Korpus "Sprachlogik: Zeichensetzung" (`src/data/sprachlogik.rs`).
///
/// **Saetze aus einer Grammatik, nicht aus einem Text.** Damit ist die
/// Kommaposition **konstruktiv bekannt** - es gibt nichts zu annotieren und
/// nichts zu lizenzieren. Das schliesst den offenen Punkt O-L4 aus
/// `docs/programmiersprachen/sprachlogik-und-analytik.md`.
fn cmd_generate_sprachlogik(opts: &cli::SprachlogikGenOptions) -> Result<()> {
    use shiro::data::manifest::Manifest;

    let data = sprachlogik::generate(&sprachlogik::Options {
        train_records: opts.records,
        val_percent: opts.val_percent as u32,
        seed: opts.seed,
    })?;

    println!("Korpus        : Sprachlogik - Zeichensetzung (D.5.E.1)");
    println!("Seed          : {}", opts.seed);
    println!(
        "Umfang        : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );
    println!("Training      : Nebensatz, Aufzaehlung");
    println!("Held-out      : Anrede, Einschub (andere Regeln)");
    println!("Pruefung      : Kommaposition aus der Grammatik, nicht annotiert");

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let train_records: Vec<Vec<u8>> = data.train.iter().map(|a| a.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|a| a.record.clone()).collect();

    let te = write_shard_with_entry(&train_dir.join("shard-0000.bin"), &train_records, "sprach-t")?;
    let mut tm = Manifest::new(
        opts.seed,
        format!("Sprachlogik Zeichensetzung - Training ({} Datensaetze)", train_records.len()),
    );
    tm.shards.push(te);
    tm.save(train_dir.join("manifest.json"))?;

    let ve = write_shard_with_entry(&val_dir.join("shard-0000.bin"), &val_records, "sprach-v")?;
    let mut vm = Manifest::new(
        opts.seed,
        format!("Sprachlogik Zeichensetzung - Held-out ({} Datensaetze)", val_records.len()),
    );
    vm.shards.push(ve);
    vm.save(val_dir.join("manifest.json"))?;

    println!("Trainingskorpus: {}", train_dir.display());
    println!("Held-out       : {}", val_dir.display());
    Ok(())
}

fn cmd_generate_seq(opts: &cli::SeqGenOptions) -> Result<()> {
    let gen_opts = seq::Options {
        train_records: opts.records,
        val_percent: opts.val_percent,
        seed: opts.seed,
        category: None,
        level: None,
    };
    let data = seq::generate(&gen_opts)?;

    println!("Korpus       : Zahlenfolgen und Regelausfuehrung (Mathematik-Stufe, D-045)");
    println!("Seed         : {}", opts.seed);
    println!(
        "Umfang       : {} Training, {} Held-out ({} %)",
        data.train.len(),
        data.val.len(),
        opts.val_percent
    );

    let train_dir = opts.out_dir.join("train");
    let val_dir = opts.out_dir.join("val");
    let note = |what: &str| -> String {
        let mut s = what.to_string();
        s.truncate(8);
        s
    };

    let train_records: Vec<Vec<u8>> = data.train.iter().map(|r| r.record.clone()).collect();
    let val_records: Vec<Vec<u8>> = data.val.iter().map(|r| r.record.clone()).collect();

    let train_entry = write_shard_with_entry(
        &train_dir.join("shard-0000.bin"),
        &train_records,
        &note("seq-trai"),
    )?;
    let mut train_manifest = Manifest::new(
        opts.seed,
        format!(
            "Zahlenfolgen und Regelausfuehrung (D-045) - Training ({} Datensaetze)",
            train_records.len()
        ),
    );
    fill_seq_tasks(&mut train_manifest, &data.train_stats);
    train_manifest.shards.push(train_entry);
    train_manifest.save(train_dir.join("manifest.json"))?;

    if !val_records.is_empty() {
        let val_entry = write_shard_with_entry(
            &val_dir.join("shard-0000.bin"),
            &val_records,
            &note("seq-val"),
        )?;
        let mut val_manifest = Manifest::new(
            opts.seed,
            format!(
                "Zahlenfolgen und Regelausfuehrung (D-045) - Held-out ({} Datensaetze)",
                val_records.len()
            ),
        );
        fill_seq_tasks(&mut val_manifest, &data.val_stats);
        val_manifest.shards.push(val_entry);
        val_manifest.save(val_dir.join("manifest.json"))?;
    }

    write_seq_jsonl(&opts.out_dir.join("jsonl/train.jsonl"), &data.train)?;
    if !data.val.is_empty() {
        write_seq_jsonl(&opts.out_dir.join("jsonl/val.jsonl"), &data.val)?;
    }

    report_seq(&data);
    println!("Trainingsordner: {}", train_dir.display());
    println!("JSONL (lesbar) : {}", opts.out_dir.join("jsonl").display());
    if !val_records.is_empty() {
        println!("Held-out       : {}", val_dir.display());
    }
    Ok(())
}

/// Bericht je Aufgabentyp samt Shortcut-Baseline und Grenzquote.
fn report_seq(data: &seq::Generated) {
    println!("\n--- Aufgaben je Typ ---");
    println!(
        "{:<11} {:>7} {:>6} {:>7} {:>5} {:>10} {:>9} {:>9}",
        "Typ", "n", "easy", "medium", "hart", "Laenge", "Glieder", "Raten %"
    );
    for cat in seq::Category::ALL {
        if let Some(st) = data.train_stats.get(&cat) {
            println!(
                "{:<11} {:>7} {:>6} {:>7} {:>5} {:>10} {:>9.1} {:>9.1}",
                cat.short(),
                st.total,
                st.easy,
                st.medium,
                st.hard,
                format!("{}..{}", st.min_len, st.max_len),
                st.mean_steps(),
                st.shortcut_percent()
            );
        }
    }
    println!(
        "Regelkatalog : {}",
        seq::Regel::ALL
            .iter()
            .map(|r| r.name())
            .collect::<Vec<_>>()
            .join(" | ")
    );
    println!(
        "Grenze       : {:.1} % aller Datensaetze sind '{}'",
        data.quote_unentschieden(),
        seq::NICHT_ENTSCHIEDEN
    );
    println!(
        "Nutzbytes    : {} (Training) + {} (Held-out)",
        data.total_train_payload(),
        data.total_val_payload()
    );
    println!(
        "Laengster    : {} B (Grenze MAX_RECORD_LEN 4096)",
        data.max_record_len()
    );
    println!(
        "Dubletten    : {} von {} Versuchen (Training), {} vom Verifier verworfen",
        data.train_report.duplicates, data.train_report.attempts, data.train_report.rejected
    );
}

/// Fuellt `tasks` eines Manifests aus der Statistik des Zahlenfolgen-Korpus.
fn fill_seq_tasks(
    manifest: &mut Manifest,
    stats: &std::collections::BTreeMap<seq::Category, seq::TaskStat>,
) {
    for (cat, st) in stats {
        manifest.tasks.insert(cat.key().into(), st.total);
        manifest.tasks.insert(
            format!("bewegung.{}.{}", cat.short(), cat.movement()),
            st.total,
        );
        for level in [seq::Level::Easy, seq::Level::Medium, seq::Level::Hard] {
            let n = match level {
                seq::Level::Easy => st.easy,
                seq::Level::Medium => st.medium,
                seq::Level::Hard => st.hard,
            };
            if n > 0 {
                manifest
                    .tasks
                    .insert(format!("level.{}.{}", cat.short(), level.key()), n);
            }
        }
        if st.unentschieden > 0 {
            manifest.tasks.insert(
                format!("answer.{}.unentschieden", cat.short()),
                st.unentschieden,
            );
        }
    }
}

fn fill_format_tasks(
    manifest: &mut Manifest,
    stats: &std::collections::BTreeMap<formatgen::Category, formatgen::TaskStat>,
) {
    for (cat, st) in stats {
        manifest.tasks.insert(cat.key().into(), st.total);
        for level in formatgen::Level::ALL {
            let n = match level {
                formatgen::Level::Easy => st.easy,
                formatgen::Level::Medium => st.medium,
                formatgen::Level::Hard => st.hard,
            };
            if n > 0 {
                manifest
                    .tasks
                    .insert(format!("level.{}.{}", cat.short(), level.key()), n);
            }
        }
        if st.fehler > 0 {
            manifest
                .tasks
                .insert(format!("answer.{}.fehler", cat.short()), st.fehler);
        }
    }
}

/// Fuellt `tasks` eines Manifests aus der Statistik.
///
/// Aufbau der Schluessel: `logic.<kategorie>` fuer die Gesamtzahl, dazu
/// `level.<kategorie>.<stufe>` und `answer.<kategorie>.ja|nein`. Damit ist die
/// Verteilung im Manifest nachvollziehbar, und der Verifier kann spaeter pruefen,
/// ob ein Shard wirklich die angekuendigte Mischung enthaelt.
fn fill_logic_tasks(
    manifest: &mut Manifest,
    stats: &std::collections::BTreeMap<logic::Category, logic::CategoryStat>,
) {
    for (cat, st) in stats {
        manifest.tasks.insert(cat.key().into(), st.total);
        for level in logic::Level::ALL {
            let n = match level {
                logic::Level::Easy => st.easy,
                logic::Level::Medium => st.medium,
                logic::Level::Hard => st.hard,
            };
            if n > 0 {
                manifest
                    .tasks
                    .insert(format!("level.{}.{}", cat.short(), level.key()), n);
            }
        }
        if st.yes > 0 {
            manifest
                .tasks
                .insert(format!("answer.{}.ja", cat.short()), st.yes);
        }
        if st.no > 0 {
            manifest
                .tasks
                .insert(format!("answer.{}.nein", cat.short()), st.no);
        }
    }
}

/// Bericht je Aufgabentyp: Verteilung, Denkweglaenge, Antwortverhaeltnis.
///
/// Der Bericht ist Pflicht aus der Konzeptaufgabe: ohne die Verteilung sieht
/// niemand, dass ein Generator stillschweigend nur "ja" erzeugt. Die
/// Dublettenzahl je Menge ist die ehrliche Stelle fuer den Hinweis, dass der Raum
/// einer Kategorie klein ist (siehe `LOGIC_ANALYTICS.md`, offener Punkt O-2).
fn report_logic(data: &logic::Generated) {
    let sets = [
        (
            "TRAINING",
            &data.train,
            &data.train_stats,
            &data.train_report,
            data.total_train_payload(),
        ),
        (
            "HELD-OUT",
            &data.val,
            &data.val_stats,
            &data.val_report,
            data.total_val_payload(),
        ),
    ];
    for (label, records, stats, report, payload) in sets {
        println!("\n--- {label} ({} Datensaetze) ---", records.len());
        println!(
            "{:<16} {:>6} {:>5} {:>6} {:>5} {:>7} {:>11} {:>6} {:>6}",
            "Kategorie", "Anzahl", "easy", "medium", "hard", "Schritt", "Laenge", "ja", "nein"
        );
        for (cat, st) in stats {
            println!(
                "{:<16} {:>6} {:>5} {:>6} {:>5} {:>7.1} {:>11} {:>6} {:>6}",
                cat.short(),
                st.total,
                st.easy,
                st.medium,
                st.hard,
                st.mean_steps(),
                format!("{}..{}", st.min_len, st.max_len),
                st.yes + st.truth_true,
                st.no + st.truth_false
            );
        }
        println!(
            "Nutzbytes    : {payload} ({:.1} KiB)",
            payload as f64 / 1024.0
        );
        println!(
            "Verschiedene : {} von {} ({:.1} %), Dubletten verworfen: {}, Fenster {}",
            report.distinct,
            report.records,
            report.distinct_ratio() * 100.0,
            report.duplicates,
            report.recent_window
        );
    }
}

/// Validiert Shards und Manifest (e4).
fn cmd_validate_data(args: &cli::Args) -> Result<()> {
    let cfg = cli::resolve_config(args)?;
    let ds = Dataset::load(&cfg.data.dir, &cfg.data.manifest)?;
    println!("Ordner       : {}", cfg.data.dir.display());
    println!("Datensatz    : {}", ds.summary());
    for loaded in &ds.shards {
        let r = format::validate_shard(&loaded.shard)?;
        println!(
            "  {} : {} Datensaetze, Nutzbytes {}, Laenge {}..{}, Spezialbytes {}, Pruefsumme {} OK",
            loaded.entry.path,
            r.records,
            r.payload_bytes,
            r.min_len,
            r.max_len,
            r.specials,
            &loaded.entry.checksum[..8]
        );
    }
    println!("Alle Shards gueltig.");
    Ok(())
}

/// Prueft eine Checkpoint-Datei; ohne Pfad wird der neueste im Ausgabeordner genommen.
fn cmd_verify_checkpoint(path: Option<PathBuf>) -> Result<()> {
    let path = match path {
        Some(p) => p,
        None => {
            let args = cli::Args::default();
            let cfg = cli::resolve_config(&args)?;
            newest_checkpoint(&cfg.run.output_dir)?
        }
    };
    let v = checkpoint_verify::verify_file(&path)?;
    println!("Checkpoint   : {}", v.path);
    println!("Schritt      : {}", v.step);
    println!("Parameter    : {}", v.params);
    println!("Bytes        : {}", v.bytes);
    println!("Loss         : {:.6}", v.loss);
    println!("Digest       : {:016x}", v.digest);
    println!("Gegenprobe   : OK");
    Ok(())
}

/// Neueste `.bckpt`-Datei in einem Ordner.
fn newest_checkpoint(dir: &Path) -> Result<PathBuf> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    if dir.exists() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some("bckpt") {
                continue;
            }
            let t = entry.metadata()?.modified()?;
            if best.as_ref().is_none_or(|(bt, _)| t > *bt) {
                best = Some((t, p));
            }
        }
    }
    match best {
        Some((_, p)) => Ok(p),
        None => shiro::error::bail!(
            "Kein Checkpoint in {} gefunden - erst `shiro smoke` laufen lassen",
            dir.display()
        ),
    }
}

/// Modell bauen und einen Forward-Pass ohne Training rechnen.
///
/// Wird von `tests/smoke.rs` als Bibliotheksfunktion genutzt, damit der
/// Inferenzpfad auch ohne Subprozess geprueft werden kann.
pub fn forward_only(cfg: &TrainConfig, data_dir: &Path) -> Result<f32> {
    let ds = Dataset::load(data_dir, &cfg.data.manifest)?;
    let model = TinyModel::new(cfg.model.clone(), cfg.run.seed)?;
    let batch = ds.batch(None, cfg.data.batch_size, cfg.data.seq_len, 0);
    let logits = model.logits(&batch);
    Ok(model.loss(&logits, &batch))
}

// ---------------------------------------------------------------------------
// Messkette: export / chat / eval
//
// Die drei Subkommandos sind die Messkette aus `docs/verifikation.md` §7.2: ohne
// sie ist weder ein Modellordner noch eine Antwort und damit keine einzige
// Aussage ueber das Modell pruefbar. Sie aendern **keine** Gewichte - trainiert
// wird ausschliesslich in `cmd_train` bzw. `trainer::run_real`.
//
// Jedes Subkommando ist zweigeteilt: `cmd_*` liest die Konfiguration und
// formatiert die Ausgabe, `*_core` rechnet. Der Kern ist damit ohne TOML-Datei
// aufrufbar; die Integrationstests in `tests/messkette.rs` rufen das Binary auf
// und pruefen das Format der Ausgabe.
// ---------------------------------------------------------------------------

/// Lesbare Marke eines Sonderbytes, z. B. `0xFE` -> `<AUFGABE>`.
///
/// Rueckgabe `None` fuer alle 250 Inhaltsbytes. Die Schluesselnamen stammen aus
/// [`shiro::data::bytes`] - hier steht **keine** Byte-Zahl.
fn special_marker(b: u8) -> Option<&'static str> {
    use shiro::data::bytes::{B_ANSWER, B_END, B_ERROR, B_FIX, B_TASK, B_THINK};
    match b {
        B_TASK => Some("AUFGABE"),
        B_THINK => Some("DENKWEG"),
        B_ANSWER => Some("ANTWORT"),
        B_ERROR => Some("FEHLER"),
        B_FIX => Some("KORREKTUR"),
        B_END => Some("ENDE"),
        _ => None,
    }
}

/// Sonderbyte-Tabelle als JSON-Text (Grundlage von `special_bytes.json`).
///
/// Die Tabelle ersetzt die Tokenizer-Datei: Shiro hat keinen Tokenizer, das
/// Vokabular sind 256 Byte-Werte, und die Strukturmarken sind die einzige
/// Information, die ein fremder Leser sonst nicht rekonstruieren koennte
/// (`MODEL_FORMAT.md` Abschnitt 4.1). Geschrieben werden Hex-Werte, nicht
/// Dezimalzahlen - dieselbe Schreibweise wie in `docs/datenformat.md`.
fn special_bytes_json() -> Result<String> {
    use shiro::data::bytes::SPECIALS;

    let entries: Vec<serde_json::Value> = SPECIALS
        .iter()
        .map(|b| {
            let marker = special_marker(*b).unwrap_or("UNBEKANNT");
            serde_json::json!({
                "hex": format!("0x{b:02X}"),
                "value": b,
                "marker": marker,
                "angle": format!("<{marker}>"),
                "role": "strukturmarke",
            })
        })
        .collect();
    let doc = serde_json::json!({
        "format_version": 1,
        "description": "Sonderbytes des Byte-Vokabulars - ersetzt die Tokenizer-Datei",
        "vocab_size": shiro::data::bytes::VOCAB_SIZE,
        "count": SPECIALS.len(),
        "forbidden_note": "0x00 und der Bereich 0xF9..=0xFF ohne Strukturmarke sind gesperrt",
        "bytes": entries,
    });
    Ok(format!("{}\n", serde_json::to_string_pretty(&doc)?))
}

/// Byte-Folge als Text, in dem die Sonderbytes als Marken lesbar sind.
///
/// Ungueltige UTF-8-Folgen werden ersetzt (lossy) - die Ausgabe ist zum Lesen da,
/// die verbindliche Fassung steht immer im Hexdump daneben.
fn render_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for b in bytes {
        match special_marker(*b) {
            Some(name) => {
                out.push('<');
                out.push_str(name);
                out.push('>');
            }
            None => out.push_str(&String::from_utf8_lossy(&[*b])),
        }
    }
    out
}

/// Byte-Folge als Hexdump, 16 Bytes je Zeile.
fn hexdump(bytes: &[u8]) -> String {
    let mut out = String::new();
    for (i, chunk) in bytes.chunks(16).enumerate() {
        out.push_str(&format!("  {:08x}  ", i * 16));
        for (j, b) in chunk.iter().enumerate() {
            if j == 8 {
                out.push(' ');
            }
            out.push_str(&format!("{b:02X} "));
        }
        out.push('\n');
    }
    out
}

/// Dateigroesse in Bytes, oder ein Hinweis, falls sie nicht messbar ist.
fn file_size(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(m) => format!("{} Bytes", m.len()),
        Err(e) => format!("Groesse nicht messbar: {e}"),
    }
}

/// Modelldaten fuer `config.json`.
///
/// Genau die Felder aus `MODEL_FORMAT.md` Abschnitt 3, die zum Laden fehlen
/// wuerden - plus `param_count`, damit ein Empfaenger die Zahl nicht nachrechnen
/// muss. `format_version` macht spaetere Aenderungen erkennbar.
fn config_json(cfg: &ModelConfig) -> Result<String> {
    let doc = serde_json::json!({
        "format_version": 1,
        "name": cfg.name,
        "d_model": cfg.d_model,
        "n_layers": cfg.n_layers,
        "n_heads": cfg.n_heads,
        "d_ff": cfg.d_ff,
        "vocab_size": cfg.vocab_size,
        "max_seq_len": cfg.max_seq_len,
        "rope_theta": cfg.rope_theta,
        "rms_norm_eps": cfg.rms_norm_eps,
        "tie_embeddings": cfg.tie_embeddings,
        "param_count": cfg.param_count(),
    });
    Ok(format!("{}\n", serde_json::to_string_pretty(&doc)?))
}

/// Herkunft des Modellordners (Grundlage von `run.json`).
///
/// **Kein Zeitstempel**: derselbe Export soll bytegleich reproduzierbar sein, und
/// eine Uhrzeit macht jede Gegenprobe unbrauchbar. Stattdessen stehen Version,
/// Quelle-Konfiguration und das Eingabemodell darin.
fn run_json_for(
    cfg: &ModelConfig,
    seed: u64,
    config_path: &str,
    source_checkpoint: Option<&Path>,
) -> Result<String> {
    let doc = serde_json::json!({
        "format_version": 1,
        "shiro_version": shiro::VERSION,
        "source_config": config_path,
        "source_checkpoint": source_checkpoint.map(|p| p.display().to_string()),
        "seed": seed,
        "param_count": cfg.param_count(),
        "dtype": "F32",
        "notes": [
            "Gewichte liegen als F32 (Master-Stand); die Umrechnung nach f16 ist nicht Teil dieses Schritts.",
            "SHA256SUMS fehlt: ohne Hash-Abhaengigkeit (Cargo.toml) kann keine Pruefsumme geschrieben werden.",
        ],
    });
    Ok(format!("{}\n", serde_json::to_string_pretty(&doc)?))
}

/// Kern von `export`: schreibt den Modellordner und gibt die vier Dateien zurueck.
///
/// Getrennt vom Subkommando, damit Tests eine `ModelConfig` direkt bauen koennen
/// statt eine TOML-Datei zu brauchen. `config_path` ist die Herkunft, die in
/// `run.json` landet - der Pfad der TOML, aus der `cfg` gelesen wurde.
pub fn export_core(
    cfg: &ModelConfig,
    seed: u64,
    out_dir: &Path,
    checkpoint: Option<&Path>,
    config_path: &str,
) -> Result<Vec<PathBuf>> {
    use shiro::model::lm::Lm;

    cfg.validate()?;
    let device = shiro::backend::geraet()?.0;
    let mut lm = Lm::new(cfg, seed, &device)?;
    if let Some(path) = checkpoint {
        // `load_safetensors` konsumiert das Modell - die Zuweisung ist die Semantik.
        lm = lm.load_safetensors(path)?;
    }

    std::fs::create_dir_all(out_dir).map_err(|e| {
        shiro::error::anyhow!("Zielordner {} nicht anlegbar: {e}", out_dir.display())
    })?;

    let model_path = out_dir.join("model.safetensors");
    lm.save_safetensors(&model_path)?;

    // Die Begleitdateien werden erst vollstaendig gebaut und dann geschrieben:
    // eine halbe JSON-Datei waere schlimmer als keine.
    let config_path_out = out_dir.join("config.json");
    let special_path = out_dir.join("special_bytes.json");
    let run_path = out_dir.join("run.json");
    std::fs::write(&config_path_out, config_json(cfg)?)?;
    std::fs::write(&special_path, special_bytes_json()?)?;
    std::fs::write(&run_path, run_json_for(cfg, seed, config_path, checkpoint)?)?;

    Ok(vec![model_path, config_path_out, special_path, run_path])
}

/// Modellablage auf dem HuggingFace Hub (`shiro hub pull|push`).
///
/// Ohne `--features hub` gibt es weder Client noch Netzwerk-Stack; dann sagt
/// dieses Kommando, wie es gebaut werden muss, statt stumm zu scheitern.
#[cfg(feature = "hub")]
fn cmd_hub(action: cli::HubAction) -> Result<()> {
    match action {
        cli::HubAction::Pull {
            repo,
            dir,
            revision,
        } => shiro::hub::pull(&shiro::hub::PullRequest {
            repo,
            dir,
            revision,
        }),
        cli::HubAction::Push {
            repo,
            dir,
            path_in_repo,
            message,
            private,
        } => shiro::hub::push(&shiro::hub::PushRequest {
            repo,
            dir,
            path_in_repo,
            message,
            private,
        }),
    }
}

#[cfg(not(feature = "hub"))]
fn cmd_hub(_action: cli::HubAction) -> Result<()> {
    Err(shiro::error::anyhow!(
        "`shiro hub` ist nicht einkompiliert. Bauen mit: cargo build --release --features hub"
    ))
}

/// Kern von `chat`: erzeugt genau `max_new` neue Bytes, ohne Gewichtsaenderung.
pub fn chat_core(
    cfg: &ModelConfig,
    seed: u64,
    checkpoint: &Path,
    prompt: &str,
    max_new: usize,
    temperature: f32,
    top_k: usize,
) -> Result<Vec<u8>> {
    use shiro::model::lm::{Arch, Lm, Rope, Trainer};

    if max_new == 0 {
        shiro::error::bail!("--max-new muss > 0 sein");
    }
    if !checkpoint.is_file() {
        shiro::error::bail!(
            "Modell nicht gefunden: {} - erst `shiro export` laufen lassen",
            checkpoint.display()
        );
    }
    let arch = Arch::from_config(cfg)?;
    let device = shiro::backend::geraet()?.0;
    // RoPE bis zur vollen Kontextlaenge: `generate` schneidet sein Fenster selbst
    // auf `rope.seq_len`, deshalb ist die Obergrenze hier richtig.
    let rope = Rope::new(&arch, cfg.max_seq_len);
    // `chat` braucht ein trainiertes Modell; der Nullpunkt gilt nur fuer `eval`.
    let model = Lm::new(cfg, seed, &device)?.load_safetensors(checkpoint)?;
    let trainer = Trainer::for_inference(model, arch, rope, device, seed);
    let all = trainer.generate(prompt.as_bytes(), max_new, temperature, top_k, seed)?;
    // `generate` gibt Prompt + neue Bytes zurueck; hier zaehlen nur die neuen.
    Ok(all[prompt.len().min(all.len())..].to_vec())
}

/// Ergebnis einer Messung ohne Gewichtsaktualisierung.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EvalOutcome {
    /// Mittelwert des Loss ueber alle gemessenen Zielpositionen.
    pub mean_loss: f32,
    /// `exp(mean_loss)` - die Zahl, die ein Modell mit dem Zufallsraten
    /// vergleichbar macht.
    pub perplexity: f32,
    /// Datensaetze im Ordner (nicht nur die gemessenen Fenster).
    pub records: u64,
    /// Anzahl der Batches, die in den Mittelwert eingehen.
    pub batches: usize,
    /// Summe der gemessenen Zielpositionen.
    pub positions: usize,
}

/// Kern von `eval`: Mittelwert-Loss ueber den ganzen Datenordner, **ohne**
/// Gewichtsaktualisierung.
///
/// Gemessen wird mit exakt derselben Batchfolge wie im Trainer
/// (`trainer::batch_start`, `pad = 0`), damit die Zahl mit dem Trainingslog
/// vergleichbar ist. Nur `eval_step` - kein `train_step`, keine Lernrate.
pub fn eval_core(
    cfg: &ModelConfig,
    seed: u64,
    data_dir: &Path,
    manifest: &str,
    batch_size: usize,
    seq_len: usize,
    checkpoint: Option<&Path>,
) -> Result<(EvalOutcome, Option<EvalOutcome>)> {
    let ds = Dataset::load(data_dir, manifest)?;
    let device = shiro::backend::geraet()?.0;
    let baseline = measure(&ds, cfg, seed, None, batch_size, seq_len, &device)?;
    let trained = match checkpoint {
        Some(path) => Some(measure(
            &ds,
            cfg,
            seed,
            Some(path),
            batch_size,
            seq_len,
            &device,
        )?),
        None => None,
    };
    Ok((baseline, trained))
}

/// Ein Messdurchlauf. `checkpoint = None` heisst: Gewichte aus `Lm::new`.
fn measure(
    ds: &Dataset,
    cfg: &ModelConfig,
    seed: u64,
    checkpoint: Option<&Path>,
    batch_size: usize,
    seq_len: usize,
    device: &burn::prelude::Device,
) -> Result<EvalOutcome> {
    use shiro::model::lm::{Arch, Lm, Rope, Trainer};

    if batch_size == 0 {
        shiro::error::bail!("batch_size muss > 0 sein");
    }
    let arch = Arch::from_config(cfg)?;
    let rope = Rope::new(&arch, seq_len);
    let model = match checkpoint {
        Some(path) => {
            if !path.is_file() {
                shiro::error::bail!("Modell nicht gefunden: {}", path.display());
            }
            Lm::new(cfg, seed, device)?.load_safetensors(path)?
        }
        None => Lm::new(cfg, seed, device)?,
    };
    let trainer = Trainer::for_inference(model, arch, rope, device.clone(), seed);

    let total = ds.total_records() as usize;
    let mut loss_sum = 0.0f64;
    let mut positions = 0usize;
    let mut batches = 0usize;
    let mut start = 0usize;
    while start < total {
        let batch = ds.batch(Some(start), batch_size, seq_len, 0);
        let out = trainer.eval_step(&batch);
        if out.targets > 0 {
            if !out.loss.is_finite() {
                shiro::error::bail!(
                    "Loss ist nicht endlich bei Batch ab Datensatz {start}: {}",
                    out.loss
                );
            }
            loss_sum += out.loss as f64 * out.targets as f64;
            positions += out.targets;
            batches += 1;
        }
        start += batch_size;
    }
    if positions == 0 {
        shiro::error::bail!(
            "keine Zielpositionen gemessen - Datenordner {} zu klein fuer seq_len {seq_len}",
            ds.total_records()
        );
    }
    let mean_loss = (loss_sum / positions as f64) as f32;
    Ok(EvalOutcome {
        mean_loss,
        perplexity: mean_loss.exp(),
        records: ds.total_records(),
        batches,
        positions,
    })
}

/// `shiro export` - Modellordner schreiben (`MODEL_FORMAT.md` Abschnitt 4).
fn cmd_export(args: &cli::Args, out: Option<PathBuf>) -> Result<()> {
    let cfg = cli::resolve_config(args)?;
    let out_dir = out.unwrap_or_else(|| {
        PathBuf::from(format!(
            "models/{}-{}",
            cfg.model.name,
            env!("CARGO_PKG_VERSION")
        ))
    });

    println!("Konfiguration : {}", args.config.display());
    println!(
        "Modell        : {} (d_model={} layers={} heads={} vocab={} ctx={})",
        cfg.model.name,
        cfg.model.d_model,
        cfg.model.n_layers,
        cfg.model.n_heads,
        cfg.model.vocab_size,
        cfg.model.max_seq_len
    );
    println!("Parameter     : {}", cfg.model.param_count());
    println!("Seed          : {}", cfg.run.seed);
    match &args.checkpoint {
        Some(p) => println!("Quelle        : Gewichte aus {}", p.display()),
        None => println!("Quelle        : frisch initialisiert (kein --checkpoint)"),
    }
    println!("Zielordner    : {}", out_dir.display());

    let files = export_core(
        &cfg.model,
        cfg.run.seed,
        &out_dir,
        args.checkpoint.as_deref(),
        &args.config.display().to_string(),
    )?;

    println!("\n--- Geschrieben ---");
    for path in &files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        println!("{:<20} {:>12}  {}", name, file_size(path), path.display());
    }
    println!(
        "SHA256SUMS           {:>12}  FEHLT - es gibt keine Hash-Abhaengigkeit in Cargo.toml \
         (bewusst keine Aenderung)",
        "-"
    );
    println!(
        "\nHinweis: Gegenprobe mit `shiro chat --checkpoint {}/model.safetensors` und \
         `shiro eval --checkpoint {}/model.safetensors`.",
        out_dir.display(),
        out_dir.display()
    );
    Ok(())
}

/// `shiro chat` - ein Modell laden und Bytes generieren.
fn cmd_chat(
    args: &cli::Args,
    prompt: &str,
    max_new: usize,
    temperature: f32,
    top_k: usize,
) -> Result<()> {
    let cfg = cli::resolve_config(args)?;
    let Some(checkpoint) = args.checkpoint.as_deref() else {
        shiro::error::bail!(
            "chat braucht ein Modell: --checkpoint <PFAD> fehlt. Erst `shiro export --out models/x` \
             laufen lassen und dann `shiro chat --checkpoint models/x/model.safetensors`."
        );
    };

    println!("Konfiguration : {}", args.config.display());
    println!(
        "Modell        : d_model={} layers={} heads={} -> {} Parameter",
        cfg.model.d_model,
        cfg.model.n_layers,
        cfg.model.n_heads,
        cfg.model.param_count()
    );
    println!("Gewichte      : {}", checkpoint.display());
    println!(
        "Erzeugung     : max_new={max_new}, temp={temperature}, top_k={top_k}, Seed={}",
        cfg.run.seed
    );

    let new = chat_core(
        &cfg.model,
        cfg.run.seed,
        checkpoint,
        prompt,
        max_new,
        temperature,
        top_k,
    )?;

    println!("\n--- Ausgabe ---");
    println!("Prompt        : {}", render_bytes(prompt.as_bytes()));
    println!("Generiert     : {}", render_bytes(&new));
    println!("Neue Bytes    : {}", new.len());
    println!("Hex:");
    print!("{}", hexdump(&new));
    Ok(())
}

/// `shiro eval` - Baseline und (falls vorhanden) trainiertes Modell messen.
/// Ergebnis einer Trefferquotemessung.
#[derive(Debug, Clone)]
pub struct AnswerOutcome {
    /// So viele Datensaetze wurden gestellt.
    pub asked: usize,
    /// Davon nach der gewaehlten Auswertungsregel richtig.
    pub correct: usize,
    /// Davon mit **richtigem Loesungsweg** (nur im Modus M1 gemessen).
    ///
    /// **Warum das getrennt gezaehlt wird (Runde 363).** Der Auftrag bewertet drei
    /// Komponenten: Aufgabe, **Weg**, Antwort. Vorher prueften wir nur die Antwort -
    /// ein Modell, das den richtigen Weg schreibt und dann raet, war von einem, das
    /// beides kann, nicht zu unterscheiden. Der Weg gilt als richtig, wenn er dem
    /// Referenzweg entspricht; bei unseren Familien ist er deterministisch.
    pub path_correct: usize,
    /// Weg inhaltlich richtig: die Referenzantwort kommt als Zahlenfolge im
    /// erzeugten Denkweg vor (das Ergebnis wurde hergeleitet, nicht nur geraten).
    ///
    /// **Zusaetzlich seit Runde 285**, nicht statt `path_correct`: die exakte
    /// Metrik bleibt der konservative Wert. Diese zweite Metrik warnt davor,
    /// einen inhaltlich korrekten Weg mit anderem Wortlaut als falsch zu zaehlen.
    /// Sie gilt erst fuer die naechste registrierte Runde (vorher festgelegt).
    pub path_result_correct: usize,
    /// Diagnose: die ersten erzeugten Denkwege (Modus m1), damit sichtbar wird,
    /// wo das Ergebnis verloren geht. Keine Metrik, nur Belege.
    pub pfade: Vec<(usize, String, String)>,
    /// Beispiele mit Abweichung: `(Datensatznummer, erwartet, erzeugt)`.
    pub fehler: Vec<(usize, String, String)>,
}

impl AnswerOutcome {
    /// Trefferquote in Prozent.
    pub fn percent(&self) -> f64 {
        if self.asked == 0 {
            0.0
        } else {
            self.correct as f64 * 100.0 / self.asked as f64
        }
    }

    /// Trefferquote des Loesungswegs in Prozent.
    pub fn path_percent(&self) -> f64 {
        if self.asked == 0 {
            0.0
        } else {
            self.path_correct as f64 * 100.0 / self.asked as f64
        }
    }

    /// Trefferquote des inhaltlich richtigen Loesungswegs in Prozent.
    pub fn path_result_percent(&self) -> f64 {
        if self.asked == 0 {
            0.0
        } else {
            self.path_result_correct as f64 * 100.0 / self.asked as f64
        }
    }
}

/// Zahlenfolge aus Bytes extrahieren (nur ASCII-Ziffern, in Reihenfolge).
fn ziffernfolge(bytes: &[u8]) -> Vec<u8> {
    bytes
        .iter()
        .copied()
        .filter(|b| b.is_ascii_digit())
        .collect()
}

/// Alle zusammenhaengenden Ziffernfolgen im Text — die **Zahlen** eines Pfades.
///
/// **Warum es das gibt (Runde 7).** `ziffernfolge` verkettet *alle* Ziffern
/// eines Textes; die Grenzen zwischen Zahlen gehen dabei verloren. Fuer die
/// Frage „kommt die Referenzantwort im Pfad vor" ist das falsch: die Antwort
/// `307` traf damit auch in `1307`, und `12` traf in `10257` (`10 + 2 - 5 = 7`
/// ergibt die Kette `10257`). Die inhaltliche Weg-Metrik hat solche Zufallstreffer
/// mitgezaehlt.
fn zahlen_runs(bytes: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    for (i, b) in bytes.iter().enumerate() {
        if b.is_ascii_digit() {
            if start.is_none() {
                start = Some(i);
            }
        } else if let Some(s) = start.take() {
            out.push(&bytes[s..i]);
        }
    }
    if let Some(s) = start {
        out.push(&bytes[s..]);
    }
    out
}

/// Die Referenzantwort kommt als **eigene Zahl** im Pfad vor — nicht als
/// Teilstring einer laengeren Zahl.
fn pfad_enthaelt_zahl(pfad: &[u8], antwort: &[u8]) -> bool {
    let soll = ziffernfolge(antwort);
    if soll.is_empty() {
        return false;
    }
    zahlen_runs(pfad).iter().any(|r| *r == soll.as_slice())
}

fn answers_prompt_end(rec: &[u8], mode: cli::AnswersMode) -> Option<usize> {
    let marker = match mode {
        cli::AnswersMode::M1 => shiro::data::bytes::B_THINK,
        cli::AnswersMode::M2 => shiro::data::bytes::B_ANSWER,
    };
    rec.iter().position(|b| *b == marker).map(|p| p + 1)
}

fn trim_ascii_bytes(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map(|p| p + 1)
        .unwrap_or(start);
    &bytes[start..end]
}

fn m1_answer(generated: &[u8]) -> Option<Vec<u8>> {
    let end = generated
        .iter()
        .position(|b| *b == shiro::data::bytes::B_END)
        .unwrap_or(generated.len());
    let sequence = &generated[..end];
    let answer = sequence
        .iter()
        .position(|b| *b == shiro::data::bytes::B_ANSWER)?;
    Some(trim_ascii_bytes(&sequence[answer + 1..]).to_vec())
}

#[cfg(test)]
mod answers_mode_tests {
    use super::*;

    /// Baseline regression: the measured 25M reference on the clean 100-item
    /// heldout (round 309) produced 24 answer-EM, 9 exact-path and 31
    /// content-path correct. Pinning the percentage arithmetic with these
    /// real values keeps the reported numbers from drifting silently.
    #[test]
    fn baseline_percentages_match_measured_25m_reference() {
        let outcome = AnswerOutcome {
            asked: 100,
            correct: 24,
            path_correct: 9,
            path_result_correct: 31,
            pfade: Vec::new(),
            fehler: Vec::new(),
        };
        assert!((outcome.percent() - 24.0).abs() < 1e-9);
        assert!((outcome.path_percent() - 9.0).abs() < 1e-9);
        assert!((outcome.path_result_percent() - 31.0).abs() < 1e-9);
    }

    #[test]
    fn m1_prompt_excludes_reference_reasoning_and_answer() {
        let record = [
            shiro::data::bytes::B_TASK,
            b' ',
            b'Q',
            shiro::data::bytes::B_THINK,
            b' ',
            b'g',
            b'o',
            b'l',
            b'd',
            shiro::data::bytes::B_ANSWER,
            b' ',
            b'4',
            shiro::data::bytes::B_END,
        ];
        let end = answers_prompt_end(&record, cli::AnswersMode::M1).unwrap();
        assert_eq!(
            &record[..end],
            &[
                shiro::data::bytes::B_TASK,
                b' ',
                b'Q',
                shiro::data::bytes::B_THINK
            ]
        );
    }

    #[test]
    fn m1_extracts_answer_after_generated_reasoning() {
        let output = [
            b' ',
            b'1',
            b'.',
            b' ',
            b'r',
            b'e',
            b'a',
            b's',
            b'o',
            b'n',
            b' ',
            shiro::data::bytes::B_ANSWER,
            b' ',
            b'1',
            b'0',
            b'5',
            b' ',
            shiro::data::bytes::B_END,
            b'j',
            b'u',
            b'n',
            b'k',
        ];
        assert_eq!(m1_answer(&output).as_deref(), Some(b"105".as_slice()));
    }

    /// m2 prompt ends after B_ANSWER, so the gold reasoning stays in the prompt
    /// and the model only continues with the answer.
    #[test]
    fn m2_prompt_includes_gold_reasoning() {
        let record = [
            shiro::data::bytes::B_TASK,
            b' ',
            b'Q',
            shiro::data::bytes::B_THINK,
            b' ',
            b'g',
            b'o',
            b'l',
            b'd',
            shiro::data::bytes::B_ANSWER,
            b' ',
            b'4',
            shiro::data::bytes::B_END,
        ];
        let end = answers_prompt_end(&record, cli::AnswersMode::M2).unwrap();
        assert_eq!(
            &record[..end],
            &[
                shiro::data::bytes::B_TASK,
                b' ',
                b'Q',
                shiro::data::bytes::B_THINK,
                b' ',
                b'g',
                b'o',
                b'l',
                b'd',
                shiro::data::bytes::B_ANSWER,
            ]
        );
    }

    /// Content-based path check accepts a different wording when the derived
    /// result digits appear in the generated reasoning.
    #[test]
    fn ziffernfolge_findet_hergeleitetes_ergebnis() {
        let path = b" 1. Einer: 10 + 2 - 5 = 7, Entlehnung 1.";
        // Die Antwort steht als eigene Zahl im Pfad.
        assert!(pfad_enthaelt_zahl(path, b" 7 "));
        // ... aber eine falsche Zahl ist keine Herleitung.
        let wrong = b" 1. Einer: 10 + 2 - 5 = 9, Entlehnung 1.";
        assert!(!pfad_enthaelt_zahl(wrong, b" 7 "));

        // **Die Grenze zaehlt.** Genau hier war die alte Fassung falsch: sie
        // verkettete alle Ziffern und fand "307" auch in "1307" und "12" in
        // "10257" (aus `10 + 2 - 5 = 7`).
        assert!(!pfad_enthaelt_zahl(b" 1. Einer: 1307", b" 307 "));
        assert!(!pfad_enthaelt_zahl(b" 10 + 2 - 5 = 7", b" 12 "));
        // Steht die Zahl allein, zaehlt sie.
        assert!(pfad_enthaelt_zahl(b" 3. Also ist 307 das Ergebnis", b" 307 "));
    }

    /// m2 takes the answer directly from the continuation after the prompt.
    #[test]
    fn m2_extracts_answer_from_continuation() {
        let completion = [b' ', b'1', b'2', b'8', b' ', shiro::data::bytes::B_END];
        assert_eq!(
            trim_ascii_bytes(&completion[..completion.len() - 1]),
            b"128"
        );
    }
}

/// Trefferquote fuer `m1` oder `m2`. Bei `m1` bekommt das Modell nur Aufgabe und
/// Denkweg-Marke; es erzeugt Denkweg und Antwort. Bei `m2` enthaelt der Prompt
/// den Gold-Denkweg und nur die Antwort wird fortgesetzt.
///
/// Familienunabhaengig: die Antwort ist der Text zwischen der Antwortmarke und
/// `ENDE` (`0xFF`) - dieselbe Regel gilt fuer alle Korpora. Gemessen wird
/// **greedy** (Temperatur 0), also ohne Zufall und reproduzierbar.
///
/// Das ist die Zahl, die "funktioniert das Modell?" beantwortet; der Verlust
/// allein sagt nur, wie gut es die Wahrscheinlichkeit verteilt.
pub fn answers_core(
    cfg: &ModelConfig,
    seed: u64,
    data_dir: &Path,
    manifest: &str,
    checkpoint: Option<&Path>,
    limit: usize,
    mode: cli::AnswersMode,
) -> Result<(AnswerOutcome, usize)> {
    use shiro::model::lm::{Arch, Lm, Rope, Trainer};

    let man = Manifest::load(data_dir.join(manifest))?;
    let mut records: Vec<Vec<u8>> = Vec::new();
    for shard in &man.shards {
        let s = format::read_shard(data_dir.join(&shard.path))?;
        records.extend(s.records);
    }
    if records.is_empty() {
        shiro::error::bail!("kein Datensatz in {}", data_dir.display());
    }

    let arch = Arch::from_config(cfg)?;
    let device = shiro::backend::geraet()?.0;
    let rope = Rope::new(&arch, cfg.max_seq_len);
    let model = Lm::new(cfg, seed, &device)?;
    // Ohne Checkpoint bleibt es bei der Zufallsinitialisierung aus `Lm::new` - das ist
    // der Nullpunkt (Zero-Shot ohne Training), kein Sonderfall mit halbem Modell.
    let model = match checkpoint {
        Some(p) => model.load_safetensors(p)?,
        None => model,
    };
    let trainer = Trainer::for_inference(model, arch, rope, device, seed);

    // Ueber den ganzen Shard streuen, nicht die ersten N nehmen: die Datensaetze
    // liegen in Erzeugungsreihenfolge, ein Praefix waere nicht repraesentativ.
    let stride = (records.len() / limit.max(1)).max(1);
    let mut asked = 0usize;
    let mut correct = 0usize;
    let mut path_correct = 0usize;
    let mut path_result_correct = 0usize;
    let mut pfade = Vec::new();
    let mut fehler = Vec::new();
    for i in (0..records.len()).step_by(stride).take(limit) {
        let rec = &records[i];
        let Some(answer_pos) = rec.iter().position(|b| *b == shiro::data::bytes::B_ANSWER) else {
            continue;
        };
        let soll: Vec<u8> = rec[answer_pos + 1..]
            .iter()
            .copied()
            .take_while(|b| *b != shiro::data::bytes::B_END)
            .collect();
        if soll.is_empty() {
            continue;
        }
        let Some(prompt_end) = answers_prompt_end(rec, mode) else {
            continue;
        };
        let prompt = &rec[..prompt_end];
        if prompt.len() + 2 >= cfg.max_seq_len {
            continue;
        }
        let max_new = match mode {
            cli::AnswersMode::M2 => soll.len().saturating_add(2),
            cli::AnswersMode::M1 => rec.len().saturating_sub(prompt.len()).saturating_add(16),
        };
        let out = trainer.generate(prompt, max_new, 0.0, 0, seed)?;
        let leer: [u8; 0] = [];
        let completion = out.get(prompt.len()..).unwrap_or(&leer);
        let got = match mode {
            cli::AnswersMode::M1 => m1_answer(completion).unwrap_or_default(),
            cli::AnswersMode::M2 => completion
                .iter()
                .copied()
                .take_while(|b| *b != shiro::data::bytes::B_END)
                .collect(),
        };
        asked += 1;
        // **Den Weg getrennt bewerten (Runde 363).** Die Fortsetzung nach `<THINK>`
        // enthaelt Weg und Antwort; getrennt wird an `<ANSWER>`. Der Referenzweg steht
        // im Datensatz zwischen `<THINK>` und `<ANSWER>`.
        if matches!(mode, cli::AnswersMode::M1) {
            let think_pos = rec.iter().position(|b| *b == shiro::data::bytes::B_THINK);
            let soll_pfad: Vec<u8> = match think_pos {
                Some(p) => rec[p + 1..answer_pos].to_vec(),
                None => Vec::new(),
            };
            if !soll_pfad.is_empty() {
                let pfad_got: Vec<u8> = completion
                    .iter()
                    .copied()
                    .take_while(|b| *b != shiro::data::bytes::B_ANSWER)
                    .collect();
                if pfade.len() < 32 {
                    pfade.push((
                        i,
                        String::from_utf8_lossy(&soll_pfad).to_string(),
                        String::from_utf8_lossy(&pfad_got).to_string(),
                    ));
                }
                if trim_ascii_bytes(&pfad_got) == trim_ascii_bytes(&soll_pfad) {
                    path_correct += 1;
                }
                // Inhaltliche Metrik (Runde 285): die Referenzantwort muss als
                // **eigene Zahl** im erzeugten Pfad vorkommen. Ein anderer
                // Wortlaut mit demselben hergeleiteten Ergebnis zaehlt hier.
                // Seit Runde 7 mit Zahlgrenzen: die alte Fassung zaehlte auch
                // Zufallstreffer als Herleitung (siehe `zahlen_runs`).
                if pfad_enthaelt_zahl(&pfad_got, &soll) {
                    path_result_correct += 1;
                }
            }
        }
        let is_correct = match mode {
            cli::AnswersMode::M1 => trim_ascii_bytes(&got) == trim_ascii_bytes(&soll),
            cli::AnswersMode::M2 => got == soll,
        };
        if is_correct {
            correct += 1;
        } else if fehler.len() < 8 {
            fehler.push((
                i,
                String::from_utf8_lossy(&soll).into_owned(),
                String::from_utf8_lossy(&got).into_owned(),
            ));
        }
    }
    Ok((
        AnswerOutcome {
            asked,
            correct,
            path_correct,
            path_result_correct,
            pfade,
            fehler,
        },
        stride,
    ))
}

/// Agentischer Capability-Loop: `shiro agent capability run <id>` (Spec §12).
///
/// Der Ablauf steht in `shiro::agent::run`; hier wird nur die Faehigkeitsdatei
/// aufgeloest und die Zusammenfassung gedruckt. Die Registry
/// (`registry/experiments.jsonl`) traegt jede Iteration mit Begruendung.
fn cmd_agent(
    capability: &str,
    parent: Option<PathBuf>,
    weights: Option<PathBuf>,
    iterations: Option<usize>,
    eval_records: Option<usize>,
    train_steps: Option<usize>,
    pack: Option<String>,
    replay_share: Option<f64>,
    lr: Option<f32>,
    seed: Option<u64>,
    ohne_hebel: bool,
    formreplay: bool,
    dry_run: bool,
) -> Result<()> {
    let pfad = PathBuf::from(format!("configs/capabilities/{capability}.toml"));
    if !pfad.is_file() {
        shiro::error::bail!(
            "Faehigkeit '{capability}' ist nicht definiert ({} fehlt). Vorhanden: sequence_reasoning",
            pfad.display()
        );
    }
    let opts = shiro::agent::AgentOptions {
        capability_path: pfad,
        parent,
        weights,
        iterations,
        eval_records,
        train_steps,
        pack_override: pack,
        replay_override: replay_share,
        lr_override: lr,
        seed_override: seed,
        ohne_hebel,
        formreplay,
        dry_run,
        ..shiro::agent::AgentOptions::default()
    };
    let iters = shiro::agent::run(&opts)?;

    println!("\n=== Zusammenfassung ===");
    for it in &iters {
        // **Die inhaltliche Quote zuerst.** Die Gesamtquote mischt den
        // 1-Byte-Typ `vergleich` mit ein und ist deshalb als Fortschrittsmass
        // irrefuehrend; sie steht in Klammern dahinter, damit beide Zahlen
        // sichtbar bleiben, aber die richtige fuehrt.
        let n_after = it.after.as_ref().unwrap_or(&it.before);
        println!(
            "Runde {}: Paket {:<12} inhaltlich {:.1} % -> {:.1} % ({} -> {} von {})  gesamt {:.1} % -> {:.1} %  [{}]  naechste Aktion: {}",
            it.nr,
            it.pack,
            it.before.exact_match_content * 100.0,
            n_after.exact_match_content * 100.0,
            it.before.content_correct,
            n_after.content_correct,
            n_after.content_asked,
            it.before.exact_match * 100.0,
            n_after.exact_match * 100.0,
            if it.accepted {
                "angenommen"
            } else {
                "verworfen"
            },
            it.next_action
        );
        if let Some(w) = &it.strategiewechsel {
            // O-T9 sichtbar machen: eine verworfene Runde ohne benannten
            // Strategiewechsel waere eine Wiederholung.
            println!(
                "         O-T9: {} {} -> {}",
                w.parameter, w.vorher, w.nachher
            );
        }
    }
    println!("Registry      : {}", opts.registry.display());
    Ok(())
}

/// Temperatur der pass@k-Proben der Sonde. Fest, damit die Zahl reproduzierbar
/// bleibt; sie steht im Bericht.
const PROBE_TEMPERATUR: f32 = 0.8;

fn cmd_eval(args: &cli::Args) -> Result<()> {
    let cfg = cli::resolve_config(args)?;

    // **Ursachen-Isolation (n11)** laeuft VOR der Verlustmessung und ersetzt sie.
    // Zwei Gruende: die Sonde bringt ihre eigenen Zahlen mit (Teacher forcing,
    // freie Erzeugung, Inhalt bei erzwungenem Abschluss), und die Verlustmessung
    // ueber den ganzen Ordner kostet ein Vielfaches - fuer `data/seq/val` sind es
    // 313 Batches je Baseline und je Modellstand, auf der CPU rund 36 Minuten.
    // Die Auswahlregel ist dieselbe wie bei `--answers` (jeder `stride`.te
    // Datensatz), damit B mit der dokumentierten Referenzzahl aus `exp-002`
    // vergleichbar bleibt.
    if args.probe {
        let Some(ckpt) = args.checkpoint.as_deref() else {
            shiro::error::bail!("--probe braucht --checkpoint");
        };
        let rep = shiro::probe::run(&shiro::probe::ProbeOptions {
            cfg: &cfg.model,
            seed: cfg.run.seed,
            checkpoint: ckpt,
            data_dir: &cfg.data.dir,
            manifest: &cfg.data.manifest,
            limit: args.answers.unwrap_or(120),
            puffer: 2,
            samples: args.probe_samples,
            temperatur: PROBE_TEMPERATUR,
        })?;
        print!("{}", rep.bericht());
        return Ok(());
    }

    // Both answer modes share this path. m2 is the diagnostic counterpart to m1:
    // it supplies the gold reasoning and measures only answer generation.
    if matches!(
        args.answers_mode,
        cli::AnswersMode::M1 | cli::AnswersMode::M2
    ) {
        let Some(limit) = args.answers else {
            shiro::error::bail!("--answers-mode m1/m2 braucht --answers <N>");
        };
        let ckpt = args.checkpoint.as_deref();
        if ckpt.is_none() && !args.untrained {
            shiro::error::bail!(
                "--answers-mode m1/m2 braucht --checkpoint oder --untrained"
            );
        }
        let (o, stride) = answers_core(
            &cfg.model,
            cfg.run.seed,
            &cfg.data.dir,
            &cfg.data.manifest,
            ckpt,
            limit,
            args.answers_mode,
        )?;
        println!("Konfiguration : {}", args.config.display());
        println!("Datenordner   : {}", cfg.data.dir.display());
        match ckpt {
            Some(p) => println!("Modell        : {}", p.display()),
            None => println!("Modell        : frisch initialisiert (Nullpunkt, kein Training)"),
        }
        println!(
            "Messmodus     : {} ({})",
            match args.answers_mode {
                cli::AnswersMode::M1 => "m1",
                cli::AnswersMode::M2 => "m2",
            },
            match args.answers_mode {
                cli::AnswersMode::M1 => "Denkweg und Antwort frei erzeugt",
                cli::AnswersMode::M2 => "Gold-Denkweg gegeben, nur Antwort erzeugt",
            }
        );
        println!("Auswahl       : jeder {stride}. Datensatz des Shards");
        println!(
            "Gefragt       : {} Datensaetze, davon richtig: {} ({:.1} %)",
            o.asked,
            o.correct,
            o.percent()
        );
        // **Die zweite Komponente des Auftrags (Runde 363).** Getrennt genannt, weil
        // "Antwort richtig, Weg falsch" eine andere Aussage ist als "beides richtig".
        println!(
            "Loesungsweg   : richtig bei {} ({:.1} %) - nur im Modus m1 gemessen",
            o.path_correct,
            o.path_percent()
        );
        println!(
            "Weg (inhaltlich): {} ({:.1} %) - Referenz-Ergebnis im Pfad hergeleitet",
            o.path_result_correct,
            o.path_result_percent()
        );
        for (i, soll, got) in &o.pfade {
            println!("  Pfad #{i}:");
            println!("    soll : {soll}");
            println!("    erzeugt: {got}");
        }
        if !o.fehler.is_empty() {
            println!("Beispiele mit Abweichung:");
            for (i, soll, got) in &o.fehler {
                println!(
                    "  #{i}: erwartet '{soll}' / erzeugt '{}'",
                    if got.is_empty() { "(leer)" } else { got }
                );
            }
        }
        return Ok(());
    }

    let (baseline, trained) = eval_core(
        &cfg.model,
        cfg.run.seed,
        &cfg.data.dir,
        &cfg.data.manifest,
        cfg.data.batch_size,
        cfg.data.seq_len,
        args.checkpoint.as_deref(),
    )?;

    println!("Konfiguration : {}", args.config.display());
    println!("Datenordner   : {}", cfg.data.dir.display());
    println!(
        "Messung       : Batch {} x {} Bytes, pad 0, ohne Gewichtsaktualisierung",
        cfg.data.batch_size, cfg.data.seq_len
    );
    println!("Seed          : {}", cfg.run.seed);
    match &args.checkpoint {
        Some(p) => println!("Modell        : {}", p.display()),
        None => println!("Modell        : nur Baseline (kein --checkpoint angegeben)"),
    }

    // Eine Tabelle, zwei Datenzeilen: Loss, Perplexitaet und die Zahl der
    // gemessenen Positionen sind nur vergleichbar, wenn sie untereinander stehen.
    println!("\n--- Messung (ohne Gewichtsaktualisierung) ---");
    println!(
        "{:<10} {:>12} {:>12} {:>8} {:>12} {:>11}",
        "Modell", "Mittel-Loss", "Perplexitaet", "Batches", "Zielposit.", "Datensaetze"
    );
    let row = |label: &str, o: &EvalOutcome| {
        println!(
            "{label:<10} {:>12.4} {:>12.1} {:>8} {:>12} {:>11}",
            o.mean_loss, o.perplexity, o.batches, o.positions, o.records
        );
    };
    row("Baseline", &baseline);
    match &trained {
        Some(t) => {
            row("Trainiert", t);
            println!(
                "{:<10} {:>+12.4} {:>+12.1} {:>8} {:>12} {:>11}",
                "Differenz",
                t.mean_loss - baseline.mean_loss,
                t.perplexity - baseline.perplexity,
                "",
                "",
                ""
            );
            println!(
                "\nUrteil        : trainiert ist {} als die Baseline (Loss)",
                if t.mean_loss < baseline.mean_loss {
                    "besser"
                } else if t.mean_loss > baseline.mean_loss {
                    "schlechter"
                } else {
                    "genau so gut"
                }
            );
        }
        None => println!("Trainiert             (nicht gemessen)"),
    }
    if trained.is_none() {
        println!(
            "\nTrainiert     : nicht gemessen - kein --checkpoint angegeben. \
             `shiro export` erzeugt models/<name>-<version>/model.safetensors."
        );
    }

    if let Some(limit) = args.answers {
        let Some(ckpt) = args.checkpoint.as_deref() else {
            shiro::error::bail!("--answers braucht --checkpoint");
        };
        let (o, stride) = answers_core(
            &cfg.model,
            cfg.run.seed,
            &cfg.data.dir,
            &cfg.data.manifest,
            Some(ckpt),
            limit,
            args.answers_mode,
        )?;
        println!("\n--- Trefferquote (m2: Gold-Denkweg vorgegeben, greedy, byte-genau) ---");
        println!("Auswahl       : jeder {stride}. Datensatz des Shards");
        println!(
            "Gefragt       : {} Datensaetze, davon richtig: {} ({:.1} %)",
            o.asked,
            o.correct,
            o.percent()
        );
        if !o.fehler.is_empty() {
            println!("Beispiele mit Abweichung:");
            for (i, soll, got) in &o.fehler {
                let got = if got.is_empty() {
                    "(leer)"
                } else {
                    got.as_str()
                };
                println!("  #{i}: erwartet '{soll}' / erzeugt '{got}'");
            }
        }
    }
    Ok(())
}
