//! Misst den Weg Host -> Geraet fuer viele kleine Tensoren gegen einen grossen.
//!
//! **Warum das existiert.** Der Kaltstart des 500M-Modells kostet auf CUDA
//! 179 s, auf der CPU 14 s bei identischer Initialisierung. Das Modell legt
//! rund 290 Parametertensoren einzeln an (`param1`/`param2` in
//! `src/model/lm.rs`), jeder mit einem eigenen `Tensor::from_data`.
//! Zusammen sind das 2 GB — bei PCIe-Bandbreite unter einer Sekunde.
//!
//! Bleibt die Frage, ob die Zeit an den Bytes haengt oder an der Zahl der
//! Aufrufe. Dieses Beispiel trennt beides:
//!   A: 290 Tensoren x 1,76M Werte  (7 MB, zusammen ~2 GB)
//!   B:   1 Tensor  x 509M Werte    (2 GB)
//!   C: 290 Tensoren x 10k Werte    (40 kB, zusammen 12 MB)
//! A gegen B misst den Aufrufpreis bei gleicher Datenmenge.
//! A gegen C misst, ob er mit der Groesse skaliert.
//!
//! Aufruf:
//!   $env:CARGO_TARGET_DIR = "target-win-cuda"
//!   cargo run --release --features cuda --example h2d_bench

use std::time::Instant;

use burn::prelude::*;
use burn::tensor::{Tensor, TensorData};

/// Zeit `count` Uebertragungen mit je `elems` Werten und gibt die Sekunden zurueck.
fn transfer_batch(device: &Device, count: usize, elems: usize, label: &str) -> f64 {
    // Die Werte werden einmal ausserhalb der Messung erzeugt: gemessen wird der
    // Transport, nicht der Zufallsgenerator (der ist seit bb03f94 parallel).
    let values: Vec<f32> = (0..elems).map(|i| (i % 97) as f32 * 0.001).collect();

    let start = Instant::now();
    let mut keep = Vec::with_capacity(count);
    for _ in 0..count {
        let t = Tensor::<2>::from_data(TensorData::new(values.clone(), [1, elems]), device);
        keep.push(t);
    }
    // Ein Sync am Ende: vorher waere nur das Einreihen gemessen.
    let _ = keep[0].clone().sum().into_data();
    let seconds = start.elapsed().as_secs_f64();

    let total_mb = (count * elems * 4) as f64 / (1024.0 * 1024.0);
    println!(
        "{:<44} {:>5} x {:>10}  {:>7.1} MB  {:>8.1} s  {:>8.2} ms/Aufruf  {:>7.1} MB/s",
        label,
        count,
        elems,
        total_mb,
        seconds,
        seconds * 1000.0 / count as f64,
        total_mb / seconds
    );
    seconds
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    let device = if arg == "cpu" {
        Device::flex()
    } else {
        Device::cuda(0)
    };
    println!("Geraet: {device:?}\n");

    // C: viele winzige Tensoren -> der Aufrufpreis ohne Datenmenge.
    transfer_batch(&device, 290, 10_000, "C  viele winzige (40 kB)");
    // A: die echte Form des Modells: 290 Tensoren a 7 MB.
    transfer_batch(&device, 290, 1_756_000, "A  Modellform (290 x 7 MB)");
    // B: dieselbe Datenmenge in einem Aufruf.
    transfer_batch(&device, 1, 509_298_176, "B  ein Tensor (2 GB)");
}
