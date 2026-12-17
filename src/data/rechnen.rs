//! Reproduzierbarer Aufgabenpool fuer Grundrechenarten.
//!
//! Faelle werden vor der Textdarstellung erzeugt und anhand ihrer kanonischen
//! Bedeutung dedupliziert. Dadurch zaehlen andere Formulierungen desselben
//! Rechenfalls nicht als neue Aufgabe. Die drei Splits erhalten disjunkte
//! semantische Faelle.

use std::collections::HashSet;
use std::path::Path;

use crate::data::bytes::{B_ANSWER, B_END, B_TASK, B_THINK};
use crate::data::format;
use crate::data::generate::Rng;
use crate::data::manifest::{Manifest, ShardEntry, checksum_hex};
use crate::error::{Result, bail};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operation {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Operation {
    const ALL: [Self; 4] = [Self::Add, Self::Subtract, Self::Multiply, Self::Divide];

    fn tag(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Subtract => "subtract",
            Self::Multiply => "multiply",
            Self::Divide => "divide",
        }
    }

    fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CaseKey(Operation, u32, u32);

#[derive(Debug, Clone)]
pub struct Options {
    /// Eindeutige semantische Trainingsfaelle.
    pub records: usize,
    pub val_records: usize,
    pub heldout_records: usize,
    pub seed: u64,
    pub max_operand: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            records: 50_000,
            val_records: 5_000,
            heldout_records: 5_000,
            seed: 424_242,
            max_operand: 9_999,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Dataset {
    pub train: Vec<Vec<u8>>,
    pub val: Vec<Vec<u8>>,
    pub heldout: Vec<Vec<u8>>,
    pub train_tasks: std::collections::BTreeMap<String, u64>,
    pub val_tasks: std::collections::BTreeMap<String, u64>,
    pub heldout_tasks: std::collections::BTreeMap<String, u64>,
}

pub fn generate(opts: &Options) -> Result<Dataset> {
    if opts.records == 0 || opts.max_operand < 20 {
        bail!("records muss > 0 und max_operand mindestens 20 sein");
    }
    let total = opts
        .records
        .checked_add(opts.val_records)
        .and_then(|n| n.checked_add(opts.heldout_records))
        .ok_or_else(|| crate::error::anyhow!("Datensatzanzahl laeuft ueber"))?;
    let mut rng = Rng::new(opts.seed);
    let mut seen = HashSet::with_capacity(total);
    let mut out = Dataset {
        train: Vec::with_capacity(opts.records),
        val: Vec::with_capacity(opts.val_records),
        heldout: Vec::with_capacity(opts.heldout_records),
        train_tasks: Default::default(),
        val_tasks: Default::default(),
        heldout_tasks: Default::default(),
    };

    for index in 0..total {
        let mut accepted = None;
        for _ in 0..100_000 {
            let op = Operation::ALL[index % Operation::ALL.len()];
            let mut a = 1 + rng.below(opts.max_operand as usize) as u32;
            let mut b = 1 + rng.below(opts.max_operand as usize) as u32;
            if op == Operation::Subtract && b > a {
                std::mem::swap(&mut a, &mut b);
            }
            // Addition and multiplication are commutative: store one canonical case.
            if matches!(op, Operation::Add | Operation::Multiply) && b < a {
                std::mem::swap(&mut a, &mut b);
            }
            if op == Operation::Divide {
                b = b.max(2);
                a = b.saturating_mul(
                    1 + rng.below((opts.max_operand / b.max(2)).max(1) as usize) as u32,
                );
            }
            let key = CaseKey(op, a, b);
            if seen.insert(key) {
                accepted = Some((op, a, b));
                break;
            }
        }
        let (op, a, b) = accepted.ok_or_else(|| {
            crate::error::anyhow!("Zielmenge eindeutiger Faelle nicht erreichbar")
        })?;
        let (answer, work) = solve(op, a, b)?;
        verify(op, a, b, answer)?;
        let split_index = if index < opts.records {
            0
        } else if index < opts.records + opts.val_records {
            1
        } else {
            2
        };
        let form = (index / Operation::ALL.len()) % 4;
        let record = render(op, a, b, &answer, &work, form, split_index);
        match split_index {
            0 => {
                out.train.push(record);
                *out.train_tasks.entry(op.tag().to_string()).or_insert(0) += 1;
            }
            1 => {
                out.val.push(record);
                *out.val_tasks.entry(op.tag().to_string()).or_insert(0) += 1;
            }
            _ => {
                out.heldout.push(record);
                *out.heldout_tasks.entry(op.tag().to_string()).or_insert(0) += 1;
            }
        }
    }
    Ok(out)
}

/// Zweite Rechenprobe; die Textdarstellung darf nie die Referenzantwort festlegen.
fn verify(op: Operation, a: u32, b: u32, answer: u64) -> Result<()> {
    let valid = match op {
        Operation::Add => answer == a as u64 + b as u64,
        Operation::Subtract => a >= b && answer + b as u64 == a as u64,
        Operation::Multiply => b != 0 && answer % b as u64 == 0 && answer / b as u64 == a as u64,
        Operation::Divide => b != 0 && a % b == 0 && answer * b as u64 == a as u64,
    };
    if !valid {
        bail!("Solver-Pruefung fehlgeschlagen: {a} {} {b}", op.symbol());
    }
    Ok(())
}

fn solve(op: Operation, a: u32, b: u32) -> Result<(u64, String)> {
    let (answer, work) = match op {
        Operation::Add => {
            let n = a as u64 + b as u64;
            (n, format!("{a} + {b} = {n}"))
        }
        Operation::Subtract => {
            if b > a {
                bail!("ungueltiger Subtraktionsfall");
            }
            let n = (a - b) as u64;
            (n, format!("{a} - {b} = {n}"))
        }
        Operation::Multiply => {
            let n = a as u64 * b as u64;
            (n, format!("{a} * {b} = {n}"))
        }
        Operation::Divide => {
            if b == 0 || a % b != 0 {
                bail!("Division muss ohne Rest aufgehen");
            }
            let n = (a / b) as u64;
            (n, format!("{a} = {n} * {b}; {a} / {b} = {n}"))
        }
    };
    Ok((answer, work))
}

fn render(
    op: Operation,
    a: u32,
    b: u32,
    answer: &u64,
    work: &str,
    form: usize,
    split: usize,
) -> Vec<u8> {
    let prompt = match (split, form) {
        (0, 0) => format!("Rechne: {a} {} {b} = ?", op.symbol()),
        (_, 0) => format!("Berechne {a} {} {b}.", op.symbol()),
        (_, 1) => format!("Welches Ergebnis hat {a} {} {b}?", op.symbol()),
        (_, 2) => format!("Finde den Wert von {a} {} {b}.", op.symbol()),
        _ => format!("Wie viel ist {a} {} {b}?", op.symbol()),
    };
    let mut record = Vec::with_capacity(prompt.len() + work.len() + 48);
    record.push(B_TASK);
    record.extend_from_slice(prompt.as_bytes());
    record.push(B_THINK);
    record.extend_from_slice(work.as_bytes());
    record.push(B_ANSWER);
    record.extend_from_slice(answer.to_string().as_bytes());
    record.push(B_END);
    record
}

/// Schreibt drei Splits mit Counts, Aufgabenverteilung und Shard-Pruefsummen.
pub fn write(dataset: &Dataset, out: &Path, seed: u64, max_operand: u32) -> Result<()> {
    for (name, records) in [
        ("train", &dataset.train),
        ("val", &dataset.val),
        ("heldout", &dataset.heldout),
    ] {
        let dir = out.join(name);
        let shard_path = dir.join("shard-0000.bin");
        let size = format::write_shard(&shard_path, records, "rechn-v1")?;
        let raw = std::fs::read(&shard_path)?;
        let mut manifest = Manifest::new(
            seed,
            format!("rechnen-v1; unique; max_operand={max_operand}; split={name}"),
        );
        manifest.tasks = match name {
            "train" => dataset.train_tasks.clone(),
            "val" => dataset.val_tasks.clone(),
            _ => dataset.heldout_tasks.clone(),
        };
        manifest.shards.push(ShardEntry {
            id: 0,
            path: "shard-0000.bin".into(),
            records: records.len() as u64,
            payload_bytes: records.iter().map(|r| r.len() as u64).sum(),
            file_size: size,
            checksum: checksum_hex(&raw),
        });
        manifest.save(dir.join("manifest.json"))?;
    }
    Ok(())
}
