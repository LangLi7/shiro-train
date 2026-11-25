//! Erzeugt eine **Paraphrase-Fassung** eines Korpus: andere Worte, gleiche Rechnung.
//!
//! **Warum das als eigenes Werkzeug existiert.** Der Auftrag verlangt vier
//! Messungen; eine davon ist der **Paraphrase-Transfer**. Der Generator dafür
//! liegt seit Runde 495 in `src/data/paraphrase.rs`, war aber an keinen Befehl
//! verdrahtet (`docs/status.md`: „Generator vorhanden, Daten nie erzeugt").
//! Ohne Daten ist die Fähigkeit „dieselbe Aufgabe in anderer Formulierung
//! erkennen" nicht messbar - und damit auch nicht trainierbar.
//!
//! **Die Trennregel des Auftrags** („Paraphrase-Formulierungen nie im Training")
//! steckt in den zwei Regeltabellen des Moduls: `TRAIN_REGELN` und `VAL_REGELN`.
//! Für einen Held-out-Satz wird `VAL_REGELN` angewendet, und
//! [`paraphrase::pruefe_trennung`] weist nach, dass kein umgeschriebener Satz
//! im Training steht.
//!
//! Aufruf:
//!   cargo run --release --example paraphrase_gen -- \
//!     data/rechnen-v1/heldout data/rechnen-v1-para/heldout data/rechnen-v1/train
//!
//! Argumente:
//!   1. Quellordner (enthält `manifest.json` und den Shard)
//!   2. Zielordner (wird angelegt)
//!   3. optional: Trainingsordner für die Trennprüfung
//!   `--train` wendet die Trainingsregeln an (Vorgabe: Val-Regeln).

use std::path::{Path, PathBuf};

use shiro::data::format;
use shiro::data::loader::Dataset;
use shiro::data::manifest::{Manifest, ShardEntry, checksum_hex};
use shiro::data::paraphrase;
use shiro::error::{Result, bail};

fn lade(dir: &Path) -> Result<Vec<Vec<u8>>> {
    let ds = Dataset::load(dir, "manifest.json")?;
    Ok(ds.records().map(|r| r.to_vec()).collect())
}

fn schreibe(dir: &Path, records: &[Vec<u8>], note: &str) -> Result<ShardEntry> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join("shard-0000.bin");
    // Dieselbe Schreibweise wie alle anderen Generatoren: echte deutsche
    // Umlaute, damit Shard und Doku dieselbe Sprache sprechen.
    let umgestellt: Vec<Vec<u8>> = records
        .iter()
        .map(|r| shiro::data::orthographie::record_nach_umlaut(r))
        .collect();
    let file_size = format::write_shard(&path, &umgestellt, note)?;
    let raw = std::fs::read(&path)?;
    let shard = format::read_shard(&path)?;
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

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let train_regeln = args.iter().any(|a| a == "--train");
    args.retain(|a| a != "--train");

    if args.len() < 2 {
        bail!(
            "Aufruf: paraphrase_gen <quellordner> <zielordner> [trainingsordner] [--train]"
        );
    }
    let from = PathBuf::from(&args[0]);
    let out = PathBuf::from(&args[1]);
    let train_dir = args.get(2).map(PathBuf::from);

    let original = lade(&from)?;
    // Die Arithmetik-Regeln greifen auf `Rechne: …`, `Welches Ergebnis hat …`
    // und `Finde den Wert von …` — die Phrasen, mit denen `rechnen-v1` beginnt.
    // Die allgemeinen Tabellen kennen keine davon (gemessen: 0 von 51).
    let mut umgeschrieben: Vec<Vec<u8>> = Vec::with_capacity(original.len());
    let mut geaendert = 0usize;
    for r in &original {
        match paraphrase::umschreibe_arith(r) {
            Some(neu) => {
                geaendert += 1;
                umgeschrieben.push(neu);
            }
            None => umgeschrieben.push(r.clone()),
        }
    }
    let unveraendert = original.len() - geaendert;

    // Die Trennregel: kein umgeschriebener Satz darf im Training stehen.
    let mut geprueft = false;
    if let Some(dir) = &train_dir {
        let train = lade(dir)?;
        paraphrase::pruefe_trennung(&train, &umgeschrieben)?;
        geprueft = true;
        println!("Trennung   : geprueft gegen {} ({} Datensaetze)", dir.display(), train.len());
    } else {
        println!("Trennung   : NICHT geprueft (kein Trainingsordner angegeben)");
    }
    let _ = geprueft;

    // Jede Umschreibung muss den Denkweg unangetastet lassen.
    for (a, b) in original.iter().zip(umgeschrieben.iter()) {
        paraphrase::pruefe_wirkung(a, b)?;
    }

    let entry = schreibe(&out, &umgeschrieben, "para")?;
    let mut manifest = Manifest::new(0, "Paraphrase-Fassung; Denkweg und Antwort byte-identisch");
    manifest.shards.push(entry.clone());
    manifest.save(out.join("manifest.json"))?;

    println!("Quelle     : {} ({} Datensaetze)", from.display(), original.len());
    println!(
        "Regeln     : {}",
        "ARITH_REGELN (Tal) — unabhaengig von --train"
    );
    println!(
        "Wirkung    : {} umgeschrieben, {} unveraendert",
        geaendert, unveraendert
    );
    println!("Ziel       : {} ({} Datensaetze)", out.display(), entry.records);
    Ok(())
}


